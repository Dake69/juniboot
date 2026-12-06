# Juniboot support server

This FastAPI service accepts Juniboot events and support tickets, stores them in SQLite, and posts them to a Telegram channel or forum group. Routine events are posted silently. The worker retries delivery failures and Telegram rate limits. Report IDs make HTTP retries idempotent and identify messages in Telegram.

## Configure Telegram

1. Create a bot with [BotFather](https://t.me/BotFather). Add it to the forum group and give it permission to send messages, or add it as a channel administrator with permission to post. Use a private group or channel for support requests.
2. Fill in `TELEGRAM_BOT_TOKEN` and `TELEGRAM_CHAT_ID` in the local `.env` file. The channel can be a numeric ID such as `-100…`, or `@channel_username` for a public channel. Keep the bot token on the server.
3. Keep the generated `JUNIBOOT_INGEST_TOKEN` private. On a fresh checkout, copy `.env.example` to `.env` and generate a new ingest token with `python3 -c 'import secrets; print(secrets.token_urlsafe(32))'`.

For a forum group, set all four topic IDs in `.env`. For a private link of the form `https://t.me/c/<group>/<topic>/<message>`, use `-100<group>` for the chat and `<topic>` for its topic ID. The last number identifies the linked post.

| Setting | Receives |
| --- | --- |
| `TELEGRAM_APP_THREAD_ID` | Launcher starts and reopens |
| `TELEGRAM_GAME_THREAD_ID` | Game launch requests, starts, and exits |
| `TELEGRAM_SUPPORT_THREAD_ID` | Support activity, Patreon visits, and ticket text with a reply email |
| `TELEGRAM_ERRORS_THREAD_ID` | Launcher errors, failed game launches, and game errors |

## Run locally

```sh
cd support-server
uv venv
uv pip install -r requirements.txt
.venv/bin/python -m uvicorn server:app --host 127.0.0.1 --port 8765
```

The database defaults to `data/reports.sqlite3`. With Telegram credentials left empty, the service accepts reports and keeps them pending. It picks up Telegram settings from `.env` automatically. Restart the process if you change the ingest token or database path. Use HTTPS through a reverse proxy when exposing the service to other machines.

`GET /healthz` returns basic health. `GET /v1/status`, `POST /v1/events`, and `POST /v1/support` use `Authorization: Bearer <JUNIBOOT_INGEST_TOKEN>`. The status endpoint returns queue counts. Run the tests with `.venv/bin/python -m unittest -v`.

## Connect a launcher

In **Settings → Data & support → Open data folder**, add a `reporting` object to `support.json` and restart the launcher. Keep any existing `patreonUrl` field.

```json
{
  "reporting": {
    "url": "http://127.0.0.1:8765",
    "ingestToken": "REPLACE_WITH_YOUR_SERVER_INGEST_TOKEN",
    "forwardEvents": true
  }
}
```

`forwardEvents` opts this launcher into forwarding routine events and errors. A player enters a reply email and chooses whether to send each support request via the form checkbox. The address and message go with the ticket. Local logs remain available. Reports queued while the server is offline are retried while the launcher is open. The launcher configuration contains only the ingest token. Keep it outside the repository and distribute it only to trusted clients.
