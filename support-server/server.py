import asyncio
from contextlib import asynccontextmanager, closing, suppress
from datetime import datetime, timezone
import json
import logging
import os
from pathlib import Path
import re
import secrets
import sqlite3
import time
from typing import Annotated, Literal
from uuid import UUID

from dotenv import dotenv_values
from fastapi import FastAPI, HTTPException, Request
import httpx
from pydantic import BaseModel, ConfigDict, EmailStr, Field, StringConstraints, ValidationError

ROOT = Path(__file__).resolve().parent
MAX_BODY = 16 * 1024
LOG = logging.getLogger("juniboot.support")
logging.getLogger("httpx").setLevel(logging.WARNING)

Category = Literal["launcher", "game", "mods", "other"]
Operation = Annotated[str, StringConstraints(pattern=r"^[a-z_]{1,64}$")]
EventName = Literal[
    "launcher_started", "launcher_reopened", "launcher_error", "game_launch_requested",
    "game_started", "game_exited", "game_error", "game_launch_failed", "support_opened",
    "support_submitted", "support_rejected", "patreon_opened",
]
TOPIC_SETTINGS = {
    "app": "TELEGRAM_APP_THREAD_ID",
    "game": "TELEGRAM_GAME_THREAD_ID",
    "support": "TELEGRAM_SUPPORT_THREAD_ID",
    "errors": "TELEGRAM_ERRORS_THREAD_ID",
}


class Details(BaseModel):
    model_config = ConfigDict(extra="forbid")
    command: Operation | None = None
    source: Operation | None = None
    exitCode: int | None = None
    reason: Operation | None = None
    ticketId: UUID | None = None
    category: Category | None = None


class Event(BaseModel):
    model_config = ConfigDict(extra="forbid")
    id: UUID
    timestampMs: int = Field(ge=0, le=253402300799000)
    version: Annotated[str, StringConstraints(pattern=r"^[0-9A-Za-z.+-]{1,48}$")]
    event: EventName
    details: Details


class Ticket(BaseModel):
    model_config = ConfigDict(extra="forbid")
    id: UUID
    timestampMs: int = Field(ge=0, le=253402300799000)
    category: Category
    email: EmailStr | None = Field(default=None, max_length=254)
    message: Annotated[str, StringConstraints(strip_whitespace=True, min_length=1, max_length=2000)]


class Store:
    def __init__(self, path):
        self.path = Path(path)
        self.path.parent.mkdir(parents=True, exist_ok=True, mode=0o700)
        with suppress(FileExistsError):
            os.close(os.open(self.path, os.O_CREAT | os.O_EXCL | os.O_WRONLY, 0o600))
        with closing(self.connect()) as db:
            db.execute("PRAGMA journal_mode = WAL")
            db.execute("""
                CREATE TABLE IF NOT EXISTS reports (
                    id TEXT PRIMARY KEY, kind TEXT NOT NULL, payload TEXT NOT NULL,
                    received INTEGER NOT NULL, attempts INTEGER NOT NULL DEFAULT 0,
                    next_attempt INTEGER NOT NULL DEFAULT 0, delivered INTEGER, last_error TEXT
                )
            """)
            db.execute("CREATE INDEX IF NOT EXISTS pending_reports ON reports(next_attempt, received) WHERE delivered IS NULL")

    def connect(self):
        db = sqlite3.connect(self.path, timeout=5)
        db.row_factory = sqlite3.Row
        return db

    def add(self, kind, report):
        with closing(self.connect()) as db, db:
            cursor = db.execute(
                "INSERT INTO reports(id, kind, payload, received) VALUES (?, ?, ?, ?) ON CONFLICT(id) DO NOTHING",
                (str(report.id), kind, report.model_dump_json(exclude_none=True), int(time.time())),
            )
            return cursor.rowcount == 1

    def claim(self):
        now = int(time.time())
        with closing(self.connect()) as db, db:
            db.execute("BEGIN IMMEDIATE")
            row = db.execute(
                "SELECT * FROM reports WHERE delivered IS NULL AND next_attempt <= ? ORDER BY next_attempt, received, rowid LIMIT 1",
                (now,),
            ).fetchone()
            if row:
                db.execute("UPDATE reports SET next_attempt = ?, attempts = attempts + 1 WHERE id = ?", (now + 90, row["id"]))
            return row

    def finish(self, report_id, error=None, delay=0):
        now = int(time.time())
        with closing(self.connect()) as db, db:
            db.execute("UPDATE reports SET delivered = ?, last_error = ?, next_attempt = ? WHERE id = ?",
                       (None if error else now, error, now + delay, report_id))

    def status(self):
        with closing(self.connect()) as db:
            count, pending = db.execute("SELECT COUNT(*), COUNT(*) FILTER (WHERE delivered IS NULL) FROM reports").fetchone()
            return {"total": count, "pending": pending, "delivered": count - pending}


def telegram_text(kind, data):
    stamp = datetime.fromtimestamp(data["timestampMs"] / 1000, tz=timezone.utc).isoformat(timespec="seconds")
    if kind == "support":
        text = f"Juniboot support · {data['category']}\n{stamp}\nTicket {data['id']}"
        if email := data.get("email"):
            text += f"\nReply email: {email}"
        text += "\n\n" + data["message"]
    else:
        metadata = "\n".join(f"{name} = {value}" for name, value in data["details"].items())
        text = f"Juniboot · {data['event']}\n{stamp} · v{data['version']}\nEvent {data['id']}"
        if metadata:
            text += "\n" + metadata
    return text.encode("utf-16-le")[:8000].decode("utf-16-le", errors="ignore")


def topic_for(kind, data):
    if kind == "support":
        return "support"
    event = data["event"]
    if event in {"launcher_error", "game_error", "game_launch_failed"}:
        return "errors"
    if event.startswith("game_"):
        return "game"
    if event.startswith("support_") or event == "patreon_opened":
        return "support"
    return "app"


async def deliver(client, store, config, row):
    data = json.loads(row["payload"])
    luid = row["id"]
    delay = min(3600, 5 * 2 ** min(row["attempts"], 10))
    topic = topic_for(row["kind"], data)
    message = {
        "chat_id": config["chat_id"],
        "text": telegram_text(row["kind"], data),
        "disable_notification": row["kind"] == "event" and topic != "errors",
        "link_preview_options": {"is_disabled": True},
    }
    if thread_id := config.get("threads", {}).get(topic):
        message["message_thread_id"] = thread_id
    try:
        response = await client.post(f"https://api.telegram.org/bot{config['bot_token']}/sendMessage", json=message)
        try:
            payload = response.json()
        except ValueError:
            payload = {}
        if response.is_success and isinstance(payload, dict) and payload.get("ok") is True:
            await asyncio.to_thread(store.finish, luid)
            return 1
        error = f"telegram_http_{response.status_code}"
        if response.status_code == 429 and isinstance(payload, dict):
            parameters = payload.get("parameters")
            retry = parameters.get("retry_after") if isinstance(parameters, dict) else None
            if isinstance(retry, int) and retry > 0:
                delay = max(delay, retry)
    except httpx.HTTPError:
        error = "telegram_unreachable"
    await asyncio.to_thread(store.finish, luid, error, delay)
    LOG.warning("Delivery deferred for %s (%s)", luid, error)
    return delay if error == "telegram_http_429" else 1


async def courier(store, get_telegram, client):
    while True:
        try:
            config = get_telegram()
            if config["bot_token"] and config["chat_id"]:
                if row := await asyncio.to_thread(store.claim):
                    await asyncio.sleep(await deliver(client, store, config, row))
                    continue
        except sqlite3.Error:
            LOG.warning("Telegram worker could not access the database")
        except RuntimeError as error:
            LOG.warning("Telegram settings are incomplete (%s)", error)
            await asyncio.sleep(15)
        await asyncio.sleep(2)


def configured_values():
    return {**dotenv_values(ROOT / ".env"), **os.environ}


def telegram_config():
    values = configured_values()
    bot_token = (values.get("TELEGRAM_BOT_TOKEN") or "").strip()
    chat_id = (values.get("TELEGRAM_CHAT_ID") or "").strip()
    if bot_token and not re.fullmatch(r"[0-9]+:[A-Za-z0-9_-]+", bot_token):
        raise RuntimeError("TELEGRAM_BOT_TOKEN has an invalid format")
    if chat_id and not re.fullmatch(r"(?:-?[0-9]+|@[A-Za-z0-9_]+)", chat_id):
        raise RuntimeError("TELEGRAM_CHAT_ID must be a numeric ID or @channel_username")
    threads = {}
    for topic, name in TOPIC_SETTINGS.items():
        value = (values.get(name) or "").strip()
        if value:
            if not re.fullmatch(r"[1-9][0-9]{0,9}", value) or int(value) > 2**31 - 1:
                raise RuntimeError(f"{name} must be a positive Telegram topic ID")
            threads[topic] = int(value)
    if threads and len(threads) != len(TOPIC_SETTINGS):
        raise RuntimeError("Set all four Telegram topic IDs for a forum group")
    target = int(chat_id) if chat_id and not chat_id.startswith("@") else chat_id
    return {"bot_token": bot_token, "chat_id": target, "threads": threads}


def load_config():
    values = configured_values()
    key = (values.get("JUNIBOOT_INGEST_TOKEN") or "").strip()
    if len(key) < 32 or not re.fullmatch(r"[A-Za-z0-9_-]+", key):
        raise RuntimeError("Set JUNIBOOT_INGEST_TOKEN to a URL-safe secret with at least 32 characters")
    return {"key": key, "db": values.get("JUNIBOOT_DB_PATH") or ROOT / "data/reports.sqlite3"}


def create_app(config=None, *, telegram_transport=None):
    def get_telegram():
        return config if config is not None else telegram_config()

    @asynccontextmanager
    async def lifespan(app):
        app.state.config = settings = config if config is not None else load_config()
        app.state.store = store = Store(settings["db"])
        async with httpx.AsyncClient(timeout=10, transport=telegram_transport, trust_env=False) as client:
            worker = asyncio.create_task(courier(store, get_telegram, client))
            try:
                yield
            finally:
                worker.cancel()
                with suppress(asyncio.CancelledError):
                    await worker

    app = FastAPI(title="Juniboot support", lifespan=lifespan, docs_url=None, redoc_url=None, openapi_url=None)

    def authorize(request):
        expected = f"Bearer {request.app.state.config['key']}".encode()
        if not secrets.compare_digest(request.headers.get("authorization", "").encode(), expected):
            raise HTTPException(401, "Invalid ingest token", headers={"WWW-Authenticate": "Bearer"})

    async def ingest(request, model, kind):
        authorize(request)
        body = bytearray()
        async for part in request.stream():
            if len(body) + len(part) > MAX_BODY:
                raise HTTPException(413, "Report exceeds 16 KiB")
            body.extend(part)
        try:
            report = model.model_validate_json(body)
        except ValidationError:
            raise HTTPException(422, "Invalid report") from None
        created = await asyncio.to_thread(request.app.state.store.add, kind, report)
        return {"id": report.id, "accepted": True, "duplicate": not created}

    @app.get("/healthz")
    async def health():
        return {"status": "ok"}

    @app.get("/v1/status")
    async def status(request: Request):
        authorize(request)
        try:
            telegram = get_telegram()
            configured = bool(telegram["bot_token"] and telegram["chat_id"])
        except RuntimeError:
            configured = False
        counts = await asyncio.to_thread(request.app.state.store.status)
        return {**counts, "telegramConfigured": configured}

    @app.post("/v1/events", status_code=202)
    async def events(request: Request):
        return await ingest(request, Event, "event")

    @app.post("/v1/support", status_code=202)
    async def support(request: Request):
        return await ingest(request, Ticket, "support")

    return app


app = create_app()
