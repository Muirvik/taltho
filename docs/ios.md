# Smidvi iPhone and iPad app

Native SwiftUI client for Smidvi (`ios/`), built against the complete Smidvi HTTP and WebSocket API (`shared/src/lib.rs`). Browser-only Web Push subscriptions and screen sharing remain in the web app; the related settings can be managed from the app.

## Features

- **Layout:** the list of agents, channels and threads is the start screen, with a filter for unread chats and search at the bottom. The menu key at the top left (or a swipe from the left edge) opens a drawer with Agents, Threads, Email, Schedule, Workflows, Dashboard, Marketplace, Usage, Library, Computers, Members, the other tools, your usage rings and Settings. On an iPad the list stays beside the open chat.
- **Authentication:** pair via `#pair=...` link or QR scan, sign in with password, join with an invitation code (`/api/join`), or run first-time owner setup (`/api/setup`), with full member/viewer role support.
- **Conversations:** grouped Agents, Channels (rooms), Threads and collapsible Archive, global message search with jump-to-message, `@mention` autocomplete, per-chat model/effort selector, Markdown with headings, lists, tables, quotes, code blocks with copy and charts, a suggestion for your next message, messages written offline that go out after reconnecting, collapsible thinking/tool steps, plan cards, approval cards, on-device TinyASR dictation in all five languages (English, Dutch, German, French and Spanish), read-aloud, Vault references, photo/video/GIF/file uploads and image/PDF/text previews.
- **Agents:** create, edit and delete agents, 10 colors and 12 figures with moving faces (the same drawings as the web app), an optional glow and accessory, a character (seven starters including Thinking partner, or your own text, humour, speaking up and growing with you), AI + account selection, dynamic brain options, per-agent and per-member workspace limits (Attachments, Internet and Local network), sudo/trust controls and shielded own-computer status, restart and clear.
- **Pools and providers:** choose *pool: all accounts* for an agent, see the limits of each account, set the order, pause or wake an account, move all agents to the pool, and set models, prompt cache, compaction, suggestions and environment variables for each provider.
- **Workflows, marketplace and email:** build, start, approve and stop workflows; add ready agents, examples and skills; read, search, answer and hand over mail. Mail is never stored on the device.
- **Tools:** Routines (Daily, Every, Once, Webhook with RenewHook, Run Now), Memory (CRUD + agent review), Skills (proposals, CRUD, SKILL.md/.zip import, bundled library), AI Accounts (5 services: Claude, Codex, Antigravity, OpenCode and Qwen; OAuth login and API keys, including custom endpoint URL, live `/models` fetching, model selection and editing for Qwen), Vault (all 5 kinds, Keep/Replace/Remove secret fields, live TOTP viewer with auto-clear, CSV import), Files (filters + PDF/image/text preview + Share) and SSH (agent keys, pinned host keys, connection test).
- **Settings:** all 27 personal and server settings sections, including Profile stats and activity heatmap, Preferences, Proactivity, Keyboard, Invitations, Billing, Devices and Security (with native QR generator to pair other devices), Providers and Local ACP, Personality, Agent Defaults and local iOS voices, Browser Profiles, Sites, Members, Roles, MCP Access, Audit Log, Storage cleanup, Google Apps, Updates, Remote Desktop, Import/Transfer and Experimental flags.

## Delegation and backup models

1. Open **Agents**, tap **+**, and choose **Parent agent** under **Delegation**. A parent can have multiple subagents. A subagent cannot be a parent.
2. Choose the subagent's own AI account, model and permissions. Save, then ask its parent to delegate a specific task to the subagent by name. Its result returns to the parent conversation.
3. For either kind of agent, choose **Add backup model**. Select the account and model, tap **Done**, and use the menu next to a choice to move or remove it. Save the agent to apply your changes.
4. The list supports up to eight choices in priority order. A different provider can receive conversation data and bill at different rates. Keep the list empty to disable automatic switching.

Use a server and clients with delegation support. An older server may ignore the new fields. The app warns if the server response differs from the requested parent or backups.

## Building and testing on macOS

Requires Xcode (with iOS Simulator) and `xcodegen` (`brew install xcodegen`):

```sh
bash ios/build.sh
```

This generates `ios/Smidvi.xcodeproj` and `ios/Smidvi/Assets.xcassets`, then runs the unit tests on the iOS Simulator. The generated Xcode project and assets are not committed; run the script before opening the project in Xcode.

For release checks, run `bash ios/build.sh --verify`. This requires both an iPhone and an iPad simulator running iOS 17 or newer. It runs the tests separately on each, builds the unsigned Release app for generic iOS devices and verifies the arm64 executable. The app is in `ios/.build-device/Build/Products/Release-iphoneos/Smidvi.app`. Signing and physical device testing are separate steps.

## Installing on your own iPhone or iPad

1. Run `bash ios/build.sh` once on your Mac to generate `ios/Smidvi.xcodeproj` and the app icon assets.
2. Open `ios/Smidvi.xcodeproj` in Xcode, select the **Smidvi** target > **Signing & Capabilities**, and choose your Apple ID (Personal Team or Apple Developer Team).
3. Connect your iPhone or iPad over USB (or Wi-Fi debugging), select your iPhone as the run destination and press **Run** (`Cmd+R`).
4. Note for remote access: if your public domain sits behind a login proxy (such as Authelia), connect over VPN/WireGuard to your local network address or allow `/api/hello`, `/api/pair`, `/api/login`, `/api/join`, `/api/setup`, `/api/logout`, `/ws`, `/files` and `/skills/import` through your proxy.

### Keeping it working without Xcode

An app signed with a free Apple account (Personal Team) stops opening after 7 days. Your Mac can renew it in time:

```sh
xcrun devicectl list devices          # the identifier of your iPhone or iPad
sh ios/renew.sh --hourly DEVICE TEAM  # TEAM is the 10-character ID of your Apple team
```

From then on the Mac checks every hour. With fewer than 3 days left it builds the app again and installs it over the old one, so your server and sign-in stay. The Mac must be awake and unlocked at some moment in those days, and the device must be connected by cable or on the same Wi-Fi with Xcode's wireless debugging. If it does not work and there are fewer than 2 days left, the Mac shows a message.

`sh ios/renew.sh --status` shows until when the app works, `--now` renews at once and `--stop` ends the checks.

## Local speech recognition

The Xcode project copies the TinyASR folder into the app. A recording is limited to 60 seconds. The app converts mono samples to 16 kHz and runs the bundled WebAssembly recognizer inside a nonpersistent WebKit view without navigating to a website. The selected app language determines the model. Review the transcript before inserting it into a draft. Leaving the sheet or entering the background cancels recording. Only microphone permission is needed. Reading replies aloud uses AVSpeechSynthesizer.
