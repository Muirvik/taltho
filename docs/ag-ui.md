# AG-UI endpoint

Smidvi exposes its agents through the [AG-UI protocol](https://docs.ag-ui.com/introduction), version 1.0, over HTTP and Server-Sent Events. The endpoint uses the same device authentication as the app: send `Authorization: Bearer DEVICE_KEY` or a signed-in Smidvi cookie.

## Endpoints

- `POST /ag-ui` accepts one `RunAgentInput` JSON object and answers with `Content-Type: text/event-stream`.
- `GET /ag-ui/capabilities` returns an `AgentCapabilities` object in the AG-UI 1.0 shape.
- Both routes require a signed-in device. They are not public without a device key.

Create a device key by pairing a device with `POST /api/pair` or by signing in with `POST /api/login` and `key: true`. Do not put the key in logs or shared files.

## Request

```json
{
  "threadId": "thread-1",
  "runId": "run-1",
  "protocolVersion": "1.0",
  "messages": [
    { "id": "u1", "role": "user", "content": "Hello" }
  ],
  "context": [
    { "description": "Workspace", "value": "Smidvi" }
  ],
  "tools": [],
  "state": {},
  "forwardedProps": {
    "agentId": "AGENT_ID",
    "chatId": "OPTIONAL_EXISTING_CHAT_ID"
  }
}
```

- `threadId`, `runId` and `messages` are required. `runId` must be unique per run; the same `runId` is idempotent when the underlying Smidvi message id matches.
- `threadId` maps to one deterministic direct chat (`agui-` plus a hash). Use `forwardedProps.chatId` to bind an existing Smidvi chat instead.
- Without `forwardedProps.chatId`, a new thread picks `forwardedProps.agentId` or `forwardedProps.agent` by agent id, handle or name. Without either, Smidvi uses the first main agent. Members can only use threads they can already access; creating a new AG-UI thread is owner-only.
- The last `user` message supplies the prompt. String content and `text` content parts are used; non-text parts are skipped. `context` entries are appended to the prompt as grounding.
- `resume` entries with `status: "resolved"` or `"cancelled"` answer Smidvi questions and tool approvals. The interrupt id is the Smidvi question id. A resolved payload can be a choice id, a choice name, `true`/`false`, or `{ "choice": "..." }`.

## Response events

One POST returns one SSE stream. Each `data:` line is one AG-UI event JSON object. Events use LF framing and the stream ends after the terminal event.

Supported events:

- Lifecycle: `RUN_STARTED` with `protocolVersion: "1.0"`, `RUN_FINISHED` with `success`, `cancelled` or `interrupt` outcome, and `RUN_ERROR`.
- Text: `TEXT_MESSAGE_START`, `TEXT_MESSAGE_CONTENT`, `TEXT_MESSAGE_END`.
- Reasoning: `REASONING_START`, `REASONING_MESSAGE_START`, `REASONING_MESSAGE_CONTENT`, `REASONING_MESSAGE_END`, `REASONING_END`.
- Tools: `TOOL_CALL_START`, `TOOL_CALL_ARGS`, `TOOL_CALL_END`, `TOOL_CALL_RESULT`.
- Activity: `ACTIVITY_SNAPSHOT` for plans.
- Custom: `CUSTOM` with `smidvi.file` and `smidvi.notice` values for files and Smidvi notices.
- Interrupts: `RUN_FINISHED` with `outcome.type: "interrupt"` and an `interrupts` array containing the question id, reason (`approval` or `choice`), message, response schema and choices metadata. The next run on the same thread sends `resume` to continue.

## Capabilities

`GET /ag-ui/capabilities` reports the current main agent identity and the supported groups: SSE streaming, Smidvi tools, reasoning, code execution, multi-agent delegation, human-in-the-loop approvals and interrupts. Client-provided frontend tools are accepted in the input schema but not executed by Smidvi; the model keeps using its own Smidvi tools. State snapshots and state deltas are not emitted; conversation history lives in the mapped Smidvi chat.

## Example

```bash
curl -N http://127.0.0.1:8790/ag-ui \
  -H "Authorization: Bearer $SMIDVI_DEVICE_KEY" \
  -H 'Content-Type: application/json' \
  -H 'Accept: text/event-stream' \
  -d '{"threadId":"demo-1","runId":"run-1","messages":[{"id":"u1","role":"user","content":"Hello"}]}'
```

Include `forwardedProps.agentId` when Smidvi has more than one main agent.
