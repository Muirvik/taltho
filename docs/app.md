# Connecting your own app

An iPhone app can use the same API as the web app. Messages use JSON. File uploads and downloads use raw bytes.

## 1. Sign in

Show the owner a field for the address and the pairing code, or read the QR code. It holds `https://ADDRESS/#pair=XXXX-XXXX`.

```bash
curl -X POST https://ADDRESS/api/pair -H 'content-type: application/json' \
  -d '{"code":"XXXX-XXXX","device":"My iPhone","key":true}'
# {"key":"..."}
```

Read the code from the URL fragment. Never log the link or forward the code to another server. Each code works once and expires after ten minutes. A new code, ten wrong attempts, a password change or signing out cancels the previous code. On HTTP 401, ask for a new code. On HTTP 429, wait before trying again.

With a name and password it is `POST /api/login` with `{"name":"...","password":"...","device":"My iPhone","key":true}`.

Store the key in Keychain. Send it to the paired server as `Authorization: Bearer KEY`. To sign out, send `POST /api/logout` with that header and remove the local key. The owner can also sign out a device in Settings. After revocation, protected requests return HTTP 401.

`GET /api/hello` needs no key and tells the version and whether there is an owner.

## 2. Open the line

Open a WebSocket to `/ws` with the same `Authorization` header. Every question gets a number:

```json
{"id":1,"ask":"start"}
{"id":2,"ask":{"messages":{"chat":"CHAT_ID","before":null}}}
{"id":3,"ask":{"send":{"id":"a-new-id-from-the-app","chat":"CHAT_ID","text":"Hello","files":[]}}}
```

The answer has the same number: `{"answer":{"id":1,"answer":{"start":{...}}}}`, or `{"refused":{"id":1,"why":"gone"}}`. `start` holds everything for the first screen: agents, chats, open questions and who is at work.

In between, events come in by themselves as `{"event":{...}}`: a new `message`, a `part` of it, `more` text while an agent writes, and a `question` that needs a decision (`{"decide":{"question":"ID","choice":"..."}}`).

After a lost connection, open the line again, ask `start`, and ask the open chat for its messages. Use the same `id` when you send a message again: it is never delivered twice.

All questions, answers and events are in [`shared/src/lib.rs`](../shared/src/lib.rs) under `Ask`, `Answer` and `Event`.

Each `Agent` also carries optional `parent` (the main agent ID when it is a sub-agent; one level deep), `fallbacks` (an ordered list of up to 8 `AgentModel` entries `{brain, options, account, local_login}` tried in order when the primary model fails before output) and `limits` (`AgentLimits`: `{no_files, offline}` alongside `network` for local network access). Per-member overrides live on `Member.limits` (a map of agent ID to `MemberLimits`: `{no_files, offline, lan}`), and `Start.workspace_limits` signals server support. Clients that edit an existing agent must preserve these fields. `glow` (true or false) and `accessory` (`none`, `glasses`, `shades`, `headphones`, `cap`, `beanie`, `top_hat`, `crown`, `wizard`, `bow_tie` or `flower`) dress up the face. `figure` chooses the face itself (`auto` follows from the id, or `bot`, `cloud`, `mushroom`, `sprout`, `jelly`, `crystal`, `cat`, `ghost`, `star`, `flame`, `ice_cream` or `planet`), and `hat` (`none` or `cowboy`) replaces the accessory. It is a field of its own so that an older server or app can still read the agent. `persona` is the character: `{voice, candid, humor, grow}`, where `voice` is free text of at most 8000 bytes and `humor` is `none`, `some` or `lots`. The server keeps the stored values of all of these when a client leaves them out. Members never see `persona`, and it plays no part in their chats.

The Qwen key account supports a custom OpenAI-compatible `base_url`, a list of selectable `models` and a default `model`. Use `Ask::AccountModels` to fetch available models from `<base_url>/models` (with a pasted key or a stored `account_id`), `Ask::UpdateAccountKey` to edit an existing key account without re-entering the key, and pass optional `account` in `Ask::Brain` so model choices reflect that specific account.

## 3. Files

`POST /files?name=photo.jpg` with the file as the body gives a file that you can put in `files` of `send`. Download it from `/files/ID/NAME`. Both need the `Authorization` header.
