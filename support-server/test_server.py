import json
from pathlib import Path
import tempfile
import unittest
from uuid import uuid4

import httpx

from server import Event, Store, Ticket, create_app, deliver


def event_payload():
    return {"id": str(uuid4()), "timestampMs": 1700000000000, "version": "0.6.2",
            "event": "game_started", "details": {}}


class IngestTests(unittest.IsolatedAsyncioTestCase):
    async def test_auth_validation_and_deduplication(self):
        with tempfile.TemporaryDirectory() as directory:
            key = "a" * 32
            config = {"key": key, "bot_token": "", "chat_id": "", "db": Path(directory) / "test.db"}
            auth = {"Authorization": f"Bearer {key}"}
            event = event_payload()
            app = create_app(config)
            async with app.router.lifespan_context(app), httpx.AsyncClient(
                transport=httpx.ASGITransport(app=app), base_url="http://test",
            ) as client:
                self.assertEqual((await client.post("/v1/events", json=event)).status_code, 401)
                response = await client.post("/v1/events", json=event, headers=auth)
                self.assertEqual(response.status_code, 202)
                self.assertFalse(response.json()["duplicate"])
                duplicate = await client.post("/v1/events", json=event, headers=auth)
                self.assertTrue(duplicate.json()["duplicate"])
                event["details"]["unexpected"] = "test value"
                self.assertEqual((await client.post("/v1/events", json=event, headers=auth)).status_code, 422)
                self.assertEqual((await client.post("/v1/events", content=b" " * 16385, headers=auth)).status_code, 413)
                ticket = {"id": str(uuid4()), "timestampMs": 1700000000000,
                          "category": "game", "email": "player@example.org", "message": "Testing support"}
                bad_ticket = {**ticket, "email": "missing-domain"}
                self.assertEqual((await client.post("/v1/support", json=bad_ticket, headers=auth)).status_code, 422)
                self.assertEqual((await client.post("/v1/support", json=ticket, headers=auth)).status_code, 202)
                self.assertEqual((await client.get("/v1/status", headers=auth)).json(), {
                    "total": 2, "pending": 2, "delivered": 0, "telegramConfigured": False,
                })


class TelegramTests(unittest.IsolatedAsyncioTestCase):
    async def test_posts_ticket_and_retries_limited_event(self):
        with tempfile.TemporaryDirectory() as directory:
            store = Store(Path(directory) / "test.db")
            config = {"bot_token": "123:test", "chat_id": "-100123"}
            store.add("support", Ticket(id=uuid4(), timestampMs=1700000000000,
                                        category="game", message="Testing support 😺"))
            store.add("event", Event.model_validate(event_payload()))
            posts = []

            def telegram(request):
                posts.append(json.loads(request.content))
                if len(posts) == 1:
                    return httpx.Response(200, json={"ok": True})
                return httpx.Response(429, json={"ok": False, "parameters": {"retry_after": 30}})

            async with httpx.AsyncClient(transport=httpx.MockTransport(telegram)) as client:
                await deliver(client, store, config, store.claim())
                await deliver(client, store, config, store.claim())
            self.assertEqual(posts[0]["chat_id"], "-100123")
            self.assertIn("Testing support 😺", posts[0]["text"])
            self.assertFalse(posts[0]["disable_notification"])
            self.assertTrue(posts[1]["disable_notification"])
            self.assertIsNone(store.claim())
            self.assertEqual(store.status(), {"total": 2, "pending": 1, "delivered": 1})

    async def test_routes_posts_and_keeps_reply_email_in_support_only(self):
        with tempfile.TemporaryDirectory() as directory:
            store = Store(Path(directory) / "test.db")
            config = {"bot_token": "123:test", "chat_id": -100123,
                      "threads": {"app": 2, "game": 3, "support": 4, "errors": 5}}
            for name in ("launcher_started", "game_started", "game_exited", "support_submitted", "game_launch_failed"):
                payload = event_payload()
                payload["event"] = name
                store.add("event", Event.model_validate(payload))
            store.add("support", Ticket(id=uuid4(), timestampMs=1700000000000, category="mods",
                                        email="player@example.org", message="Testing support"))
            posts = []

            def telegram(request):
                posts.append(json.loads(request.content))
                return httpx.Response(200, json={"ok": True})

            async with httpx.AsyncClient(transport=httpx.MockTransport(telegram)) as client:
                for _ in range(6):
                    await deliver(client, store, config, store.claim())
            self.assertEqual([post["message_thread_id"] for post in posts], [2, 3, 3, 4, 5, 4])
            self.assertTrue(all(post["chat_id"] == -100123 for post in posts))
            self.assertIn("Reply email: player@example.org", posts[-1]["text"])
            self.assertFalse(any("player@example.org" in post["text"] for post in posts[:-1]))
            self.assertFalse(posts[4]["disable_notification"])
