// Comprehensive unit tests verifying Swift models, wire encoding/decoding and domain helpers against shared/src/lib.rs.

import XCTest
@testable import Smidvi

final class ProtocolTests: XCTestCase {
    func testAttachmentLimitsSurviveEditing() throws {
        var agent = Agent(id: "a1", name: "Test")
        XCTAssertNil(agent.limits)
        agent.limits = AgentLimits(no_files: true, offline: false)
        let stored = try JSONEncoder().encode(agent)
        XCTAssertEqual(try JSONDecoder().decode(Agent.self, from: stored).limits, agent.limits)
        let edit = MemberEdit(id: "m", name: "Test", role: "member", active: true,
                              allowed_agents: ["a1", "a2"], full_agents: [],
                              limits: ["a1": MemberLimits(no_files: false, offline: true, lan: false)])
        let data = try JSONEncoder().encode(CallFrame(id: 1, ask: .saveMember(edit)))
        let obj = try XCTUnwrap(JSONSerialization.jsonObject(with: data) as? [String: Any])
        let ask = try XCTUnwrap(obj["ask"] as? [String: Any])
        let member = try XCTUnwrap(ask["save_member"] as? [String: Any])
        let limits = try XCTUnwrap(member["limits"] as? [String: [String: Bool]])
        XCTAssertEqual(limits["a1"], ["no_files": false, "offline": true, "lan": false])
        XCTAssertNil(limits["a2"])
    }

    func testAuthorDecodingAndEncodingMatchesRust() throws {
        let decoder = JSONDecoder()
        let encoder = JSONEncoder()

        XCTAssertEqual(try decoder.decode(Author.self, from: Data("\"owner\"".utf8)), .owner)
        XCTAssertEqual(try decoder.decode(Author.self, from: Data("\"smidvi\"".utf8)), .smidvi)
        XCTAssertEqual(
            try decoder.decode(Author.self, from: Data("{\"agent\":\"a1\"}".utf8)),
            .agent("a1")
        )

        let encodedAgent = String(data: try encoder.encode(Author.agent("a1")), encoding: .utf8)
        XCTAssertEqual(encodedAgent, "{\"agent\":\"a1\"}")
    }

    func testFullStartAndEventsDecodeFromRustJSON() throws {
        let startJSON = """
        {
          "answer": {
            "id": 1,
            "answer": {
              "start": {
                "owner": "Sam",
                "version": "0.3.2",
                "zone": "Europe/Dublin",
                "rights": "full",
                "container": false,
                "sudo_set": true,
                "near": "http://10.20.30.40:8790",
                "max_upload_mb": 64,
                "agents": [{
                  "id":"ag1","name":"Genie","color":"#e39d5c","role":"Assistant",
                  "instructions":"Be clear","brain":"claude","options":{"model":"opus"},
                  "trust":"allow","network":true,"account":"acc1","local_login":false,
                  "sudo_mode":"ask","at":1700000000000
                }],
                "chats": [{
                  "id":"c1","kind":"direct","title":"","members":["ag1"],"parent":null,
                  "options":{"thought_level":"high"},"at":1700000000000,"unread":2,
                  "archived":false,"last":"Hallo","people":[]
                }],
                "brains": [{
                  "id":"claude","name":"Claude","problem":"",
                  "settings":[{"id":"model","name":"Model","description":"","category":"model","value":"opus","choices":[{"value":"opus","name":"Opus","description":"","group":""}]}]
                }],
                "routines": [{
                  "id":"r1","name":"Morning","agent":"ag1","prompt":"Check status",
                  "when":{"daily":{"hour":8,"minute":30,"days":[1,2,3,4,5]}},
                  "on":true,"next":1700005000000,"last":null,"chat":"c2","hook":null
                }],
                "skills": [{
                  "id":"s1","name":"deploy","description":"Safe deploy","on":true,
                  "all_agents":true,"agents":[],"at":1700000000000,"updated":1700000000000
                }],
                "skill_proposals": [],
                "questions": [],
                "working": [["c1","ag1"]],
                "member": null
              }
            }
          }
        }
        """
        let said = try JSONDecoder().decode(SaidFrame.self, from: Data(startJSON.utf8))
        guard case .answer(let id, .start(let start)) = said else {
            return XCTFail("Expected start answer")
        }
        XCTAssertEqual(id, 1)
        XCTAssertEqual(start.owner, "Sam")
        XCTAssertEqual(start.rights, .full)
        XCTAssertTrue(start.sudo_set)
        XCTAssertEqual(start.agents.first?.trust, .allow)
        XCTAssertEqual(start.agents.first?.sudo_mode, .ask)
        XCTAssertEqual(start.agents.first?.options["model"], .string("opus"))
        XCTAssertEqual(start.chats.first?.options["thought_level"], .string("high"))
        XCTAssertEqual(start.brains.first?.settings.first?.choices.first?.value, "opus")
        XCTAssertEqual(start.routines.first?.when, .daily(hour: 8, minute: 30, days: [1, 2, 3, 4, 5]))
        XCTAssertEqual(start.skills.first?.name, "deploy")
    }

    func testAllEventKindsDecodeProperly() throws {
        let decoder = JSONDecoder()

        let rightsEv = try decoder.decode(SaidFrame.self, from: Data("{\"event\":{\"rights\":{\"mode\":\"shielded\"}}}".utf8))
        XCTAssertEqual(rightsEv, .event(.rights(mode: .shielded)))

        let routineGone = try decoder.decode(SaidFrame.self, from: Data("{\"event\":{\"routine_gone\":{\"id\":\"r9\"}}}".utf8))
        XCTAssertEqual(routineGone, .event(.routineGone(id: "r9")))

        let accEv = try decoder.decode(SaidFrame.self, from: Data("""
        {"event":{"account":{"id":"a1","service":"qwen_token_plan","name":"Qwen","kind":"key","status":"connected"}}}
        """.utf8))
        guard case .event(.account(let acc)) = accEv else { return XCTFail("Expected account event") }
        XCTAssertEqual(acc.service, .qwen)
        XCTAssertEqual(acc.kind, .key)
        XCTAssertEqual(acc.status, .connected)

        let skillProp = try decoder.decode(SaidFrame.self, from: Data("""
        {"event":{"skill_proposal":{"id":"p1","agent":"ag1","name":"review","description":"Code review","body":"# Steps","why":"Repeated","target":null,"at":100}}}
        """.utf8))
        guard case .event(.skillProposal(let p)) = skillProp else { return XCTFail("Expected proposal event") }
        XCTAssertEqual(p.name, "review")
    }

    func testSecretChangeAndRoutineWhenRoundTripMatchesRust() throws {
        let encoder = JSONEncoder()
        let decoder = JSONDecoder()

        XCTAssertEqual(String(data: try encoder.encode(SecretChange.keep), encoding: .utf8), "\"keep\"")
        XCTAssertEqual(String(data: try encoder.encode(SecretChange.remove), encoding: .utf8), "\"remove\"")
        XCTAssertEqual(String(data: try encoder.encode(SecretChange.replace("s3cr3t")), encoding: .utf8), "{\"replace\":\"s3cr3t\"}")

        XCTAssertEqual(try decoder.decode(SecretChange.self, from: Data("\"keep\"".utf8)), .keep)
        XCTAssertEqual(try decoder.decode(SecretChange.self, from: Data("\"remove\"".utf8)), .remove)
        XCTAssertEqual(try decoder.decode(SecretChange.self, from: Data("{\"replace\":\"abc\"}".utf8)), .replace("abc"))

        XCTAssertEqual(String(data: try encoder.encode(RoutineWhen.called), encoding: .utf8), "\"called\"")
        let every = try encoder.encode(RoutineWhen.every(minutes: 30))
        XCTAssertEqual(try decoder.decode(RoutineWhen.self, from: every), .every(minutes: 30))
        let once = try encoder.encode(RoutineWhen.once(at: 1700000000000))
        XCTAssertEqual(try decoder.decode(RoutineWhen.self, from: once), .once(at: 1700000000000))
    }

    func testCallAskVariantsEncodeInRustWireFormat() throws {
        let encoder = JSONEncoder()

        let startData = try encoder.encode(CallFrame(id: 1, ask: .start))
        let startObj = try JSONSerialization.jsonObject(with: startData) as? [String: Any]
        XCTAssertEqual(startObj?["ask"] as? String, "start")

        let settingsData = try encoder.encode(CallFrame(id: 2, ask: .settings))
        let settingsObj = try JSONSerialization.jsonObject(with: settingsData) as? [String: Any]
        XCTAssertEqual(settingsObj?["ask"] as? String, "settings")

        let messagesData = try encoder.encode(CallFrame(id: 3, ask: .messages(chat: "c1", before: nil)))
        let messagesObj = try JSONSerialization.jsonObject(with: messagesData) as? [String: Any]
        let messagesBody = (messagesObj?["ask"] as? [String: Any])?["messages"] as? [String: Any]
        XCTAssertEqual(messagesBody?["chat"] as? String, "c1")
        XCTAssertTrue(messagesBody?.keys.contains("before") == true)

        let vaultInput = VaultItemInput(
            id: "",
            name: "GitHub",
            kind: .login,
            username: "sam",
            url: "https://github.com",
            env_name: "",
            agents: ["ag1"],
            fields: [VaultField(name: "password", change: .replace("pw"))]
        )
        let vaultData = try encoder.encode(CallFrame(id: 4, ask: .saveVaultItem(vaultInput)))
        let vaultObj = try JSONSerialization.jsonObject(with: vaultData) as? [String: Any]
        let saveVault = (vaultObj?["ask"] as? [String: Any])?["save_vault_item"] as? [String: Any]
        XCTAssertEqual(saveVault?["kind"] as? String, "login")
        XCTAssertEqual(saveVault?["name"] as? String, "GitHub")

        let inviteData = try encoder.encode(CallFrame(id: 5, ask: .createInvite(label: "Guest", role: "viewer", hours: 24, max_uses: 1)))
        let inviteObj = try JSONSerialization.jsonObject(with: inviteData) as? [String: Any]
        let createInv = (inviteObj?["ask"] as? [String: Any])?["create_invite"] as? [String: Any]
        XCTAssertEqual(createInv?["hours"] as? Int, 24)
    }

    func testDomainHelpersMatchWebAppBehavior() {
        let l = L10n(lang: .en)
        XCTAssertEqual(SmidviHelpers.handle("Big Bob!"), "bigbob")
        XCTAssertEqual(SmidviHelpers.loginLink(in: "Open https://example.com/auth and paste")?.absoluteString, "https://example.com/auth")
        XCTAssertNil(SmidviHelpers.loginLink(in: "Open http://insecure.example/auth"))
        XCTAssertEqual(SmidviHelpers.loginCode(in: "Enter code: ABCD-1234 now"), "ABCD-1234")
        XCTAssertNil(SmidviHelpers.loginCode(in: "Paste code here if prompted"))

        let perm = SmidviHelpers.readablePermission("{\"command\":\"ls -la\",\"cwd\":\"/tmp\"}")
        XCTAssertEqual(perm.main, "ls -la")
        XCTAssertNotNil(perm.raw)

        let brains = [Brain(id: "claude", name: "Claude"), Brain(id: "codex", name: "Codex")]
        let accounts = [Account(id: "a1", service: .claude, name: "Work", kind: .login, status: .connected)]
        let choices = SmidviHelpers.aiChoices(brains: brains, accounts: accounts, fullRights: false, current: "claude|a1", l: l)
        XCTAssertEqual(choices.map(\.value), ["claude|a1", "claude|pool", "codex|"])
        XCTAssertEqual(choices.first?.label, "Claude (Work)")
        XCTAssertFalse(choices[0].unlinked)
        XCTAssertFalse(choices[1].unlinked)
        XCTAssertTrue(choices[2].unlinked)

        let fullChoices = SmidviHelpers.aiChoices(brains: brains, accounts: accounts, fullRights: true, current: "claude|a1", l: l)
        XCTAssertEqual(fullChoices.map(\.value), ["claude|a1", "claude|pool", "codex|local"])
        let emptyFull = SmidviHelpers.aiChoices(brains: brains, accounts: [], fullRights: true, current: "", l: l)
        XCTAssertEqual(emptyFull.map(\.value), ["claude|local", "codex|local"])
        let legacyBrains = [Brain(id: "qwen", name: "Qwen"), Brain(id: "qwen_token_plan", name: "Qwen Token Plan")]
        let legacyChoices = SmidviHelpers.aiChoices(brains: legacyBrains, accounts: [], fullRights: false, current: "", l: l)
        XCTAssertEqual(legacyChoices.map(\.value), ["qwen|"])

        XCTAssertEqual(SmidviHelpers.fileKind(of: SmidviFile(id: "1", name: "doc.pdf", mime: "application/octet-stream", size: 10)), .pdf)
        XCTAssertEqual(SmidviHelpers.fileKind(of: SmidviFile(id: "2", name: "notes.md", mime: "text/markdown", size: 10)), .text)
        XCTAssertEqual(SmidviHelpers.fileKind(of: SmidviFile(id: "3", name: "clip.mp4", mime: "video/mp4", size: 10)), .video)
        XCTAssertEqual(SmidviHelpers.fileKind(of: SmidviFile(id: "4", name: "clip.webm", mime: "video/webm", size: 10)), .video)
        XCTAssertTrue(SmidviHelpers.isGif(SmidviFile(id: "5", name: "anim.gif", mime: "image/gif", size: 10)))
        XCTAssertFalse(SmidviHelpers.isGif(SmidviFile(id: "6", name: "pic.png", mime: "image/png", size: 10)))
        XCTAssertTrue(SmidviHelpers.isNativeVideo(SmidviFile(id: "7", name: "clip.mp4", mime: "video/mp4", size: 10)))
        XCTAssertTrue(SmidviHelpers.isNativeVideo(SmidviFile(id: "8", name: "clip.mov", mime: "video/quicktime", size: 10)))
        XCTAssertFalse(SmidviHelpers.isNativeVideo(SmidviFile(id: "9", name: "clip.webm", mime: "video/webm", size: 10)))
        XCTAssertEqual(SmidviHelpers.preferredVideoExtension(SmidviFile(id: "10", name: "clip", mime: "video/mp4", size: 10)), "mp4")
        XCTAssertNil(SmidviHelpers.preferredVideoExtension(SmidviFile(id: "11", name: "clip.mp4", mime: "video/mp4", size: 10)))
        XCTAssertEqual(SmidviHelpers.whenDescription(.daily(hour: 9, minute: 5, days: [1, 2, 3, 4, 5]), zone: "UTC", l: l), "Weekdays at 09:05")
    }

    func testAnimatedImageDecoderDecodesMultiFrameGif() {
        // Minimal valid 2-frame 1x1 GIF89a with 100ms delay per frame.
        let bytes: [UInt8] = [
            0x47, 0x49, 0x46, 0x38, 0x39, 0x61, 0x01, 0x00, 0x01, 0x00, 0x80, 0x00, 0x00,
            0xFF, 0x00, 0x00, 0x00, 0x00, 0xFF,
            0x21, 0xF9, 0x04, 0x00, 0x0A, 0x00, 0x00, 0x00,
            0x2C, 0x00, 0x00, 0x00, 0x00, 0x01, 0x00, 0x01, 0x00, 0x00, 0x02, 0x02, 0x44, 0x01, 0x00,
            0x21, 0xF9, 0x04, 0x00, 0x0A, 0x00, 0x00, 0x00,
            0x2C, 0x00, 0x00, 0x00, 0x00, 0x01, 0x00, 0x01, 0x00, 0x00, 0x02, 0x02, 0x4C, 0x01, 0x00,
            0x3B
        ]
        let decoded = AnimatedImageDecoder.decode(data: Data(bytes))
        XCTAssertNotNil(decoded)
        XCTAssertEqual(decoded?.frames.count, 2)
        XCTAssertEqual(decoded?.isAnimated, true)
        XCTAssertGreaterThanOrEqual(decoded?.duration ?? 0, 0.15)
        XCTAssertEqual(AnimatedImageDecoder.pixelSize(of: Data(bytes)), CGSize(width: 1, height: 1))
    }

    func testAnimatedImagesStayWithinTheirMemoryLimit() {
        let limit = 64 << 20
        for (width, height, count) in [(12000.0, 8000.0, 1), (4000.0, 3000.0, 1000), (1920, 1080, 240), (498, 498, 60), (100, 8000, 500), (1, 1, 2)] {
            let b = AnimatedImageDecoder.budget(size: CGSize(width: width, height: height), count: count, maxFrames: 240, maxPixelSize: 1600, maxBytes: limit)
            let scale = Double(b.side) / max(width, height)
            let used = (width * scale).rounded(.up) * (height * scale).rounded(.up) * 4 * Double(b.frames)
            XCTAssertLessThanOrEqual(used, Double(limit))
            XCTAssertGreaterThanOrEqual(b.frames, min(count, 100))
            XCTAssertLessThanOrEqual(b.side, 1600)
        }
        // A usual GIF keeps every frame and its own size.
        let usual = AnimatedImageDecoder.budget(size: CGSize(width: 320, height: 240), count: 40, maxFrames: 240, maxPixelSize: 900, maxBytes: limit)
        XCTAssertEqual(usual.side, 320)
        XCTAssertEqual(usual.frames, 40)
    }

    func testWaitingEventAndReassignAskRoundTrip() throws {
        let json = #"{"event":{"waiting":{"chat":"c1","agent":"a1","on":true}}}"#
        let frame = try JSONDecoder().decode(SaidFrame.self, from: Data(json.utf8))
        XCTAssertEqual(frame, .event(.waiting(chat: "c1", agent: "a1", on: true)))

        let call = CallFrame(id: 7, ask: .reassign(chat: "c1", from: "a1", to: "a2"))
        let encoded = try JSONEncoder().encode(call)
        let obj = try XCTUnwrap(JSONSerialization.jsonObject(with: encoded) as? [String: Any])
        let ask = try XCTUnwrap(obj["ask"] as? [String: Any])
        let reassign = try XCTUnwrap(ask["reassign"] as? [String: Any])
        XCTAssertEqual(reassign["chat"] as? String, "c1")
        XCTAssertEqual(reassign["from"] as? String, "a1")
        XCTAssertEqual(reassign["to"] as? String, "a2")
    }

    func testPairingInputParsesLinksAndLocalAddresses() {
        let full = PairingInput.parse(address: "https://smidvi.example.com/#pair=abcd-1234")
        XCTAssertEqual(full.baseURL, "https://smidvi.example.com")
        XCTAssertEqual(full.code, "ABCD-1234")

        let lan = PairingInput.parse(address: "192.168.1.20:8791", code: "efgh-5678")
        XCTAssertEqual(lan.baseURL, "http://192.168.1.20:8791")
        XCTAssertEqual(lan.code, "EFGH-5678")

        let pub = PairingInput.parse(address: "smidvi.example.com/")
        XCTAssertEqual(pub.baseURL, "https://smidvi.example.com")
    }

    func testStreamMergeHandlesUTF8ByteOffsets() {
        let emoji = "Hoi 🧞‍♂️"
        let offset = emoji.utf8.count
        XCTAssertEqual(StreamMerge.append(existing: emoji, from: offset, chunk: "!"), "Hoi 🧞‍♂️!")
        XCTAssertEqual(StreamMerge.append(existing: "Hello world", from: 6, chunk: "Smidvi"), "Hello Smidvi")
        XCTAssertNil(StreamMerge.append(existing: "Hi", from: 99, chunk: "gap"))
    }

    func testSettingsAndWorkspaceAnswersDecodeFromRustJSON() throws {
        let decoder = JSONDecoder()

        let settingsJSON = """
        {
          "answer": {
            "id": 10,
            "answer": {
              "settings": {
                "profile": {"id":"owner","name":"Sam","display_name":"Sam","bio":"Hi","avatar_file":"","share_enabled":true,"share_id":"x","updated":1},
                "stats": {"tokens_total":1200,"tokens_year":1200,"tokens_today":50,"tokens_estimated":true,"busiest_day":"2026-12-30","busiest_day_tokens":300,"messages_total":20,"messages_year":20,"current_streak":3,"longest_streak":5,"longest_from":"2026-12-26","longest_to":"2026-12-30","active_days_year":4,"heatmap":[{"day":"2026-12-30","count":5}],"providers":[{"name":"claude","value":1200}],"models":[{"name":"opus","value":1200}],"teammates":[{"agent":"ag1","name":"Genie","tokens":1200,"messages":20}]},
                "preferences": {"send_key":"enter","chat_sort":"unread_first","show_steps":false,"show_acp_notices":false,"compact_messages":false,"share_referrer":false,"language":"nl","theme":"dark","bubble_style":"full","chat_background":"default","text_weight":"normal","letter_spacing":"normal","chat_text_size":"normal","chat_line_height":"normal","chat_width":"standard","wallpaper_file":"","glass":true,"moving_faces":true,"pixel_animations":true,"start_animation":true,"push_to_talk":[],"live_codex":false,"live_codex_model":"","live_codex_account":"","live_gemini":false,"notifications":{"questions":true,"approvals":true,"signin_requests":true,"browser_handoffs":true,"answers":true,"failures":true,"routine_results":true,"thread_replies":true,"only_my_agents":false,"exceptions":[],"share_usage_metadata":false,"away_only":false,"away_after_seconds":30,"task_sound":"none","action_sound":"none","proactivity":true}},
                "shortcuts": [{"action":"search","keys":"Ctrl+K"}],
                "proactivity": {"enabled":true,"deadlines":true,"answers":true,"next_steps":true,"ideas":false,"ongoing":true,"notifications":true,"sources":[],"servers":[],"primary_agent":"","updated":1,"interval_minutes":60,"last_run":null},
                "server": {"server_name":"Smidvi","server_logo":"","signal_server":"auto","external_content":false,"email_enabled":false,"updated":1},
                "providers": {"default_provider":"claude","default_model":"","default_effort":"","auto_discover_local":false,"scan_hosts":[],"providers":[{"id":"claude","name":"Claude","kind":"acp","connected":true,"accounts":1,"detail":"","update_state":"","models":["opus"]}],"local_models":[],"acp_agents":[],"refreshed_at":null,"note":""},
                "personality": {"answer_style":"natural","own_behavior":true,"about_me":"","rules":"","updated":1},
                "defaults": {"timezone":"Europe/Dublin","threads_total":0,"parallel_per_agent":4,"max_agents":100,"credits_enabled":false,"ask_above_credits":50,"local_scripts":false,"start_new_chats":true,"plan_before_long_tasks":true,"steer_while_working":"steer","include_in_commits":false,"speech_to_text_model":"parakeet-tdt-0.6b-v3","gemini_key_set":false,"agents":[],"voices":[],"updated":1},
                "memory": {"memories_per_agent":512,"review_every_turns":10,"skills_per_agent":128,"skill_learning":"ask","learn_from_browser":false,"updated":1},
                "storage": {"total_bytes":4096,"disk_free_bytes":1000000,"measured_at":1,"categories":[{"id":"chat_history","name":"Chat history","bytes":4096}],"agents":[],"settings":{"auto_cleanup":false,"max_total_bytes":0,"cleanup_after_hours":24,"updated":1}},
                "updates": {"current_version":"0.3.2","host_managed":true,"detail":"","checked_at":null,"settings":{"check_on_start":false,"updated":1},"latest_version":"0.3.2","update_available":false,"check_error":"","release_url":""},
                "external_desktop": {"access":"nobody","updated":1},
                "google_apps": {"enabled":false,"updated":1},
                "browser_profiles": [],
                "sites": [],
                "mcp_access": {"enabled":false,"rules":[],"updated":1},
                "experimental": {"flags":[{"id":"live_speech","enabled":false,"description":"Live speech"}],"updated":1},
                "invites": [],
                "billing": {"settings":{"credits_enabled":false,"balance":0,"ask_above":50,"updated":1},"usage":{"tokens_total":1200,"tokens_year":1200,"tokens_today":50,"tokens_estimated":true,"busiest_day":"","busiest_day_tokens":0,"messages_total":20,"messages_year":20,"current_streak":0,"longest_streak":0,"longest_from":"","longest_to":"","active_days_year":0,"heatmap":[],"providers":[],"models":[],"teammates":[]}},
                "roles": [],
                "members": [],
                "vault_count": 2,
                "audit_count": 5
              }
            }
          }
        }
        """
        let said = try decoder.decode(SaidFrame.self, from: Data(settingsJSON.utf8))
        guard case .answer(10, .settings(let s)) = said else {
            return XCTFail("Expected settings answer")
        }
        XCTAssertEqual(s.profile.display_name, "Sam")
        XCTAssertEqual(s.preferences.language, .nl)
        XCTAssertEqual(s.preferences.theme, .dark)
        XCTAssertEqual(s.defaults.timezone, "Europe/Dublin")
        XCTAssertEqual(s.vault_count, 2)

        let totpJSON = """
        {"answer":{"id":11,"answer":{"totp":{"item_id":"v1","item_name":"GH","code":"123456","seconds_left":22,"period":30,"digits":6,"at":1700000000000}}}}
        """
        let totpSaid = try decoder.decode(SaidFrame.self, from: Data(totpJSON.utf8))
        guard case .answer(11, .totp(let totp)) = totpSaid else {
            return XCTFail("Expected totp answer")
        }
        XCTAssertEqual(totp.code, "123456")
        XCTAssertEqual(totp.seconds_left, 22)

        let auditJSON = """
        {"answer":{"id":12,"answer":{"audit":{"entries":[{"id":"e1","at":100,"actor":"Sam","action":"save_site","target":"s1","before":"","after":"ok"}],"more":false}}}}
        """
        let auditSaid = try decoder.decode(SaidFrame.self, from: Data(auditJSON.utf8))
        guard case .answer(12, .audit(let page)) = auditSaid else {
            return XCTFail("Expected audit answer")
        }
        XCTAssertEqual(page.entries.first?.action, "save_site")
        XCTAssertFalse(page.more)
    }
}

private final class AttachmentResponse: URLProtocol {
    static let contents = Data(repeating: 65, count: 65536) + Data("end of document".utf8)
    override class func canInit(with request: URLRequest) -> Bool { true }
    override class func canonicalRequest(for request: URLRequest) -> URLRequest { request }
    override func stopLoading() {}
    override func startLoading() {
        let partial = request.value(forHTTPHeaderField: "Range") == "bytes=0-65535"
        let bytes = partial ? Self.contents.prefix(65536) : Self.contents
        let response = HTTPURLResponse(url: request.url!, statusCode: partial ? 206 : 200,
                                       httpVersion: nil, headerFields: ["Content-Length": String(bytes.count)])!
        client?.urlProtocol(self, didReceive: response, cacheStoragePolicy: .notAllowed)
        client?.urlProtocol(self, didLoad: bytes)
        client?.urlProtocolDidFinishLoading(self)
    }
}

final class TransportTests: XCTestCase {
    func testShareUsesFullFileAfterRangedPreview() async throws {
        let config = URLSessionConfiguration.ephemeral
        config.protocolClasses = [AttachmentResponse.self]
        let client = SmidviHTTPClient(config: config)
        let base = "https://example.invalid"
        let file = SmidviFile(id: "test", name: "large.txt", mime: "text/plain", size: UInt64(AttachmentResponse.contents.count))
        let preview = try await client.downloadFile(baseURL: base, key: "", file: file, maxBytes: 65536)
        XCTAssertEqual(preview.count, 65536)
        let export = try await client.exportFile(baseURL: base, key: "", file: file, preview: preview)
        defer { export.cleanup() }
        XCTAssertEqual(try Data(contentsOf: export.url), AttachmentResponse.contents)
    }

    func testShareIsolatedAndIncompleteFileRejected() throws {
        let file = SmidviFile(id: "a", name: "plan.txt", mime: "text/plain", size: 3)
        let a = try FileExport.stage(file: file) { try Data("ABC".utf8).write(to: $0) }
        defer { a.cleanup() }
        let b = try FileExport.stage(file: file) { try Data("XYZ".utf8).write(to: $0) }
        defer { b.cleanup() }
        XCTAssertNotEqual(a.url, b.url)
        XCTAssertEqual(try Data(contentsOf: a.url), Data("ABC".utf8))
        XCTAssertEqual(try Data(contentsOf: b.url), Data("XYZ".utf8))
        XCTAssertThrowsError(try FileExport.stage(file: file) { try Data("AB".utf8).write(to: $0) })
        XCTAssertEqual(FileExport.safeName(".."), "file")
        XCTAssertFalse(FileExport.safeName("../name").contains("/"))
    }

    func testUploadNamesWithPlus() throws {
        let url = try SmidviHTTPClient().uploadURL(baseURL: "https://example.invalid", fileName: "C++ & notes.txt", chatId: "a+b")
        XCTAssertEqual(url.query, "name=C%2B%2B%20%26%20notes.txt&chat=a%2Bb")
    }

    func testPublicAddressNeverInferredAsLocalByPrefix() {
        for host in ["172.15.0.5", "172.32.0.1", "10.example.org", "192.168.1.1.example.org"] {
            XCTAssertEqual(PairingInput.normalizeAddress(host), "https://" + host)
        }
        for host in ["10.20.30.40:8790", "172.16.0.1", "172.31.0.9", "dev.local"] {
            XCTAssertEqual(PairingInput.normalizeAddress(host), "http://" + host)
        }
    }

    func testUnreadableRepliesRetainTheirRequestID() throws {
        for raw in [#"{"answer":{"id":9,"answer":{"start":42}}}"#,
                    #"{"answer":{"id":9,"answer":{"new_kind":"x"}}}"#,
                    #"{"refused":{"id":9}}"#] {
            XCTAssertEqual(try JSONDecoder().decode(SaidFrame.self, from: Data(raw.utf8)), .invalidReply(id: 9))
        }
        let valid = #"{"answer":{"id":10,"answer":"done"}}"#
        XCTAssertEqual(try JSONDecoder().decode(SaidFrame.self, from: Data(valid.utf8)), .answer(id: 10, answer: .done))
    }
}

extension ProtocolTests {
    func testCreateSubagentUsesServerIDAndKeepsOrderedBackups() throws {
        let agent = Agent(id: "draft", name: "Scout", brain: "worker", options: ["model": .string("small")],
            parent: "lead", fallbacks: [
                AgentModel(brain: "worker", options: ["model": .string("medium"), "fast": .bool(true)], account: "a1"),
                AgentModel(brain: "other", local_login: true)
            ])
        let create = agent.forSaving(existing: nil)
        let encoded = try JSONEncoder().encode(AskPayload.saveAgent(create))
        let wire = try JSONDecoder().decode([String: Agent].self, from: encoded)
        let saved = try XCTUnwrap(wire["save_agent"])
        XCTAssertEqual(saved.id, "")
        XCTAssertEqual(saved.parent, "lead")
        XCTAssertEqual(saved.fallbacks, agent.fallbacks)
        XCTAssertEqual(saved.options["model"], .string("small"))
        XCTAssertEqual(saved.forSaving(existing: Agent(id: "server-id")).id, "server-id")
    }

    func testOldAgentAndIncomingBackupModel() throws {
        let legacy = try JSONDecoder().decode(Agent.self, from: Data(#"{"id":"old","brain":"custom"}"#.utf8))
        XCTAssertNil(legacy.parent)
        XCTAssertTrue(legacy.fallbacks.isEmpty)
        let raw = #"{"id":"child","parent":"lead","fallbacks":[{"brain":"alt","options":{"model":"lite"},"account":null,"local_login":true}]}"#
        let update = try JSONDecoder().decode(Agent.self, from: Data(raw.utf8))
        XCTAssertEqual(update.parent, "lead")
        XCTAssertEqual(update.fallbacks, [AgentModel(brain: "alt", options: ["model": .string("lite")], local_login: true)])
    }

    func testParentEligibilityAndUnlink() {
        let lead = Agent(id: "lead")
        let child = Agent(id: "child", parent: "lead")
        let other = Agent(id: "other")
        let all = [lead, child, other]
        XCTAssertEqual(child.parentChoices(in: all).map(\.id), ["lead", "other"])
        XCTAssertTrue(lead.parentChoices(in: all).isEmpty)
        var draft = other
        draft.parent = "child"
        XCTAssertFalse(draft.validRouting(in: all))
        draft.parent = "other"
        XCTAssertFalse(draft.validRouting(in: all))
        draft.parent = nil
        XCTAssertTrue(draft.validRouting(in: all))
    }

    func testFailoverNotice() {
        let nl = L10n(lang: .nl)
        XCTAssertEqual(SmidviHelpers.routingNotice("#failover test", l: nl), "Reservemodel nam over · test")
        XCTAssertEqual(SmidviHelpers.routingNotice("#failover test\tsmall\tWerk\t2", l: nl), "Reservemodel nam over · test · small · Werk")
        XCTAssertEqual(SmidviHelpers.routingNotice("#failoverX", l: nl), "#failoverX")
        XCTAssertEqual(SmidviHelpers.routingNotice("note", l: nl), "note")
    }

    func testExplicitUnlinkAndRemoveLastBackup() throws {
        let old = Agent(id: "worker", brain: "engine", parent: "lead", fallbacks: [AgentModel(brain: "alt")])
        var draft = old
        draft.parent = nil
        draft.fallbacks = []
        let data = try JSONEncoder().encode(AskPayload.saveAgent(draft.forSaving(existing: old)))
        let frame = try XCTUnwrap(JSONSerialization.jsonObject(with: data) as? [String: [String: Any]])
        XCTAssertTrue(frame["save_agent"]?["parent"] is NSNull)
        XCTAssertEqual((frame["save_agent"]?["fallbacks"] as? [Any])?.count, 0)
    }

    func testModelOrderDuplicatesAndLimit() {
        var a = Agent(brain: "main")
        a.fallbacks = [a.primaryModel]
        XCTAssertFalse(a.validRouting(in: []))
        a.fallbacks = (1...8).map { AgentModel(brain: "main", options: ["model": .string("choice\($0)")]) }
        a.fallbacks.swapAt(0, 7)
        XCTAssertEqual(a.fallbacks.first?.options["model"], .string("choice8"))
        XCTAssertTrue(a.validRouting(in: []))
        a.fallbacks.append(AgentModel(brain: "ninth"))
        XCTAssertFalse(a.validRouting(in: []))
        a.fallbacks = [a.fallbacks[0], a.fallbacks[0]]
        XCTAssertFalse(a.validRouting(in: []))
    }

    func testModelSelectionKeepsDefaultWithinLimit() {
        let pool = (0..<110).map { "m\($0)" }
        let picked = Account.modelSelection(pool, preferred: "m109", limit: 100)
        XCTAssertEqual(picked.count, 100)
        XCTAssertEqual(picked.first, "m109")
        XCTAssertEqual(Account.modelSelection(pool, preferred: "m4", limit: 12), Array(pool.prefix(12)))
        XCTAssertEqual(Account.modelSelection(pool, preferred: "custom", limit: 12).first, "custom")
    }

    func testQwenAccountModelsAndLegacyServiceNameDecodeToSingleQwen() throws {
        let raw = #"{"id":"q1","service":"qwen_token_plan","name":"Qwen","kind":"key","status":"connected","base_url":"https://coding-intl.dashscope.aliyuncs.com/v1","model":"qwen3-coder-plus","models":["qwen3-coder-plus","qwen3.5-plus"]}"#
        let acc = try JSONDecoder().decode(Account.self, from: Data(raw.utf8))
        XCTAssertEqual(acc.service, .qwen)
        XCTAssertEqual(AIService.allCases.map(\.title), ["Claude", "Codex", "Antigravity", "OpenCode", "Qwen"])
        XCTAssertEqual(acc.base_url, "https://coding-intl.dashscope.aliyuncs.com/v1")
        XCTAssertEqual(acc.model, "qwen3-coder-plus")
        XCTAssertEqual(acc.models, ["qwen3-coder-plus", "qwen3.5-plus"])

        let ans = try JSONDecoder().decode(AnswerPayload.self, from: Data(#"{"account_models":["qwen3-coder-plus","qwen3.5-plus"]}"#.utf8))
        XCTAssertEqual(ans, .accountModels(["qwen3-coder-plus", "qwen3.5-plus"]))

        let upd = try JSONEncoder().encode(AskPayload.updateAccountKey(
            id: "q1",
            key: "",
            base_url: "https://coding-intl.dashscope.aliyuncs.com/v1",
            model: "qwen3.5-plus",
            models: ["qwen3.5-plus", "qwen3-max"],
            provider: ""
        ))
        let updObj = try XCTUnwrap(JSONSerialization.jsonObject(with: upd) as? [String: [String: Any]])
        XCTAssertEqual(updObj["update_account_key"]?["base_url"] as? String, "https://coding-intl.dashscope.aliyuncs.com/v1")
        XCTAssertEqual(updObj["update_account_key"]?["models"] as? [String], ["qwen3.5-plus", "qwen3-max"])

        let brainAsk = try JSONEncoder().encode(AskPayload.brain(id: "qwen", options: [:], account: "q1"))
        let brainObj = try XCTUnwrap(JSONSerialization.jsonObject(with: brainAsk) as? [String: [String: Any]])
        XCTAssertEqual(brainObj["brain"]?["account"] as? String, "q1")
    }

    func testCharacterIsKeptAndOlderAgentsHaveNone() throws {
        let old = try JSONDecoder().decode(Agent.self, from: Data(#"{"id":"a"}"#.utf8))
        XCTAssertEqual(old.persona, Persona())
        XCTAssertFalse(old.persona.isOwn)
        let new = try JSONDecoder().decode(Agent.self, from: Data(#"{"id":"a","persona":{"voice":"Calm.","candid":true,"humor":"lots"}}"#.utf8))
        XCTAssertEqual(new.persona, Persona(voice: "Calm.", candid: true, humor: .lots, grow: false))
        XCTAssertTrue(new.persona.isOwn)
        let sent = try XCTUnwrap(JSONSerialization.jsonObject(with: JSONEncoder().encode(new)) as? [String: Any])
        let persona = try XCTUnwrap(sent["persona"] as? [String: Any])
        XCTAssertEqual(persona["voice"] as? String, "Calm.")
        XCTAssertEqual(persona["humor"] as? String, "lots")
        XCTAssertEqual(persona["grow"] as? Bool, false)
        let later = try JSONDecoder().decode(Persona.self, from: Data(#"{"humor":"constant"}"#.utf8))
        XCTAssertEqual(later.humor, Humor.none)
        XCTAssertTrue(PersonaStarter.all.contains { $0.en == "Thinking partner" && $0.candid })
        for starter in PersonaStarter.all {
            XCTAssertEqual(Set(AppLanguage.allCases.map { starter.persona($0).voice }).count, 5)
            for lang in AppLanguage.allCases {
                let p = starter.persona(lang)
                XCTAssertEqual(p.starter?.id, starter.id)
                XCTAssertTrue(p.grow && !p.isOwn && p.voice.utf8.count < Persona.voiceMost)
            }
        }
    }

    func testTextOnAnAgentColourIsReadable() {
        XCTAssertEqual(SmidviPalette.ink(on: "#1d3b8a"), .white)
        XCTAssertNotEqual(SmidviPalette.ink(on: "#e08a3c"), .white)
    }

    func testAgentFaceFieldsAndArt() throws {
        let old = try JSONDecoder().decode(Agent.self, from: Data(##"{"id":"a","name":"A","color":"#e5675c"}"##.utf8))
        XCTAssertEqual(old.accessory, Accessory.none)
        XCTAssertFalse(old.glow)
        XCTAssertEqual(old.figure, .auto)
        XCTAssertEqual(old.worn, .none)
        let new = try JSONDecoder().decode(Agent.self, from: Data(#"{"id":"a","glow":true,"accessory":"top_hat","figure":"ice_cream"}"#.utf8))
        XCTAssertEqual(new.accessory, .topHat)
        XCTAssertEqual(new.figure, .iceCream)
        let sent = try JSONSerialization.jsonObject(with: JSONEncoder().encode(new)) as? [String: Any]
        XCTAssertEqual(sent?["accessory"] as? String, "top_hat")
        XCTAssertEqual(sent?["glow"] as? Bool, true)
        XCTAssertEqual(sent?["figure"] as? String, "ice_cream")
        XCTAssertEqual(sent?["hat"] as? String, "none")
        for worn in Worn.allCases {
            var dressed = new
            dressed.worn = worn
            XCTAssertEqual(dressed.worn, worn)
            XCTAssertTrue(dressed.hat == Hat.none || dressed.accessory == Accessory.none)
        }
        let later = try JSONDecoder().decode(Agent.self, from: Data(#"{"id":"a","accessory":"jetpack","figure":"dragon","hat":"fez"}"#.utf8))
        XCTAssertEqual(later.accessory, Accessory.none)
        XCTAssertEqual(later.figure, .auto)
        XCTAssertEqual(later.hat, Hat.none)

        XCTAssertEqual(Set(FaceArt.shapes.map(\.figure)), Set(Figure.allCases).subtracting([.auto]))
        for shape in FaceArt.shapes {
            let box = shape.body.boundingRect
            XCTAssertTrue(box.minX >= 0 && box.maxX <= 40 && box.minY >= 0 && box.maxY <= 40, "\(shape.figure) \(box)")
            for layer in shape.behind + shape.over + shape.crest {
                let box = layer.box
                XCTAssertTrue(box.minX >= -6 && box.maxX <= 46 && box.minY >= -8 && box.maxY <= 44, "\(shape.figure) \(box)")
            }
        }
        XCTAssertEqual(Set(SmidviPalette.agentColors.map(\.hex)), Set(FaceArt.tints.keys))
        for accessory in Worn.allCases {
            let layers = FaceArt.drawings[accessory] ?? []
            XCTAssertEqual(layers.isEmpty, accessory == .none)
            for layer in layers {
                let box = layer.path.boundingRect
                XCTAssertTrue(box.minX >= -4 && box.maxX <= 44 && box.minY >= -12 && box.maxY <= 42, "\(accessory) \(box)")
            }
        }
        let traits = FaceTraits(id: "5ef8962cc7902568")
        XCTAssertEqual(traits, FaceTraits(id: "5ef8962cc7902568"))
        for step in 0..<400 {
            for busy in [false, true] {
                let pose = FacePose(traits, at: Double(step) * 0.1, busy: busy)
                XCTAssertTrue(pose.left > 0 && pose.left <= 1 && pose.lift >= 0 && pose.lift < 4)
            }
        }
    }

    private func json(_ ask: AskPayload) throws -> NSDictionary {
        try XCTUnwrap(JSONSerialization.jsonObject(with: JSONEncoder().encode(ask), options: .fragmentsAllowed) as? NSDictionary)
    }

    func testAsksByName() throws {
        XCTAssertEqual(String(decoding: try JSONEncoder().encode(AskPayload.word("workflows")), as: UTF8.self), "\"workflows\"")
        XCTAssertEqual(try json(.named("wake_account", Asks.Id(id: "a"))), ["wake_account": ["id": "a"]])
        XCTAssertEqual(try json(.named("continue_workflow", Asks.GoOn(run: "r", go: false))), ["continue_workflow": ["run": "r", "go": false]])
        XCTAssertEqual(try json(.named("mail", Asks.Inbox(account: "m", query: "", before: nil))), ["mail": ["account": "m", "query": ""]])
        let options = try json(.named("save_provider_options", ProviderOptions(id: "codex")))["save_provider_options"] as? NSDictionary
        XCTAssertEqual(options?["cache"] as? String, "default")
        XCTAssertEqual((options?["pool"] as? NSDictionary)?["order"] as? String, "spread")
    }

    func testLimitsRingsAndRest() throws {
        func account(_ id: String, _ more: String) throws -> Account {
            try JSONDecoder().decode(Account.self, from: Data("{\"id\":\"\(id)\",\"service\":\"codex\",\"name\":\"\(id)\",\"status\":\"connected\"\(more)}".utf8))
        }
        let meter = { (used: Int, id: String) in "{\"id\":\"\(id)\",\"label\":\"x\",\"used\":\(used),\"window\":\"PT5H\",\"resets\":null,\"full\":false}" }
        let full = try account("a", ",\"meters\":[\(meter(80, "5h"))],\"resting\":2000,\"rest_why\":\"limit\"")
        let busy = try account("b", ",\"meters\":[\(meter(40, "5h")),\(meter(95, "week/model"))]")
        let old = try account("c", "")
        XCTAssertTrue(full.isResting(at: 1000))
        XCTAssertFalse(full.isResting(at: 3000))
        XCTAssertFalse(old.paused || old.isResting(at: 1000))
        XCTAssertEqual(UsageRing.all([full, old], now: 1000).map(\.used), [100])
        XCTAssertEqual(UsageRing.all([full, busy, old], now: 1000).map(\.used), [40])
        XCTAssertEqual(UsageRing.all([old]), [])
    }

    func testVariablesAndPoolOrder() throws {
        XCTAssertEqual(ProviderOptions.variables(" A = b=c \n\nX="), [EnvVar(name: "A", value: "b=c"), EnvVar(name: "X", value: "")])
        XCTAssertNil(ProviderOptions.variables("A=b\nwrong"))
        XCTAssertNil(ProviderOptions.variables("=b"))
        var o = ProviderOptions(id: "codex")
        o.pool.accounts = ["b", "gone"]
        let list = try ["a", "b"].map { try JSONDecoder().decode(Account.self, from: Data("{\"id\":\"\($0)\",\"service\":\"codex\"}".utf8)) }
        XCTAssertEqual(o.sorted(list).map(\.id), ["b", "a"])
    }

    func testWaitingMessagesSurviveAClosedApp() throws {
        let file = OutboxFile(url: FileManager.default.temporaryDirectory.appending(path: "outbox-\(UUID().uuidString)/outbox.json"))
        let letters = [Letter(id: "1", chat: "c", text: "Hoi", files: [SmidviFile(id: "f", name: "a.txt", mime: "text/plain", size: 3)]), Letter(id: "2", chat: "c", text: "Nog iets", files: [], problem: "Vol")]
        file.save(letters, server: "https://one.test")
        XCTAssertEqual(file.load(server: "https://one.test"), letters)
        // Never to another server.
        XCTAssertEqual(file.load(server: "https://two.test"), [])
        file.save([], server: "https://one.test")
        XCTAssertFalse(FileManager.default.fileExists(atPath: file.url.path))
    }

    func testAccountNotesAreWords() {
        let l = L10n(lang: .nl)
        XCTAssertEqual(SmidviHelpers.accountNote("Codex confirmed the login with `codex login status`.", l: l), "Inloggen werkt.")
        XCTAssertEqual(SmidviHelpers.accountNote("Something else", l: l), "Something else")
    }

    func testNotesOfTheServerAreAlwaysWords() {
        for lang in AppLanguage.allCases {
            for note in ["#quota codex", "#pool_empty", "#workflow_wait 2", "#workflow_agent", "#restarted", "#failover a\tb\tpool"] {
                XCTAssertFalse(SmidviHelpers.routingNotice(note, l: L10n(lang: lang)).contains("#"), note)
            }
        }
    }

    func testChartsFollowTheRulesOfTheWeb() {
        let line = ChatChart.parse("type: lijn\ntitel: Warmte\nlabels: ma, di\nreeks: Dublin: 3, -4.5")
        XCTAssertEqual(line, ChatChart(kind: .line, title: "Warmte", labels: ["ma", "di"], series: [.init(name: "Dublin", values: [3, -4.5])]))
        XCTAssertEqual(ChatChart.parse("type: stappen\nstappen: Plan -> Bouw\nstap: Test")?.steps, ["Plan", "Bouw", "Test"])
        for bad in ["", "labels: a, b\nseries: x: 1, 2", "type: bar\nlabels: a, b\nseries: x: 1", "type: pie\nlabels: a, b\nseries: x: 0, 0", "type: pie\nlabels: a, b\nseries: x: 1, -2",
                    "type: bar\nlabels: a, b\nseries: x: 1, nan", "type: bar\nlabels: a, b\nseries: x: 1, 2\nsteps: a -> b", "type: steps\nsteps: a", "type: cube", "type: bar\nonclick: x"] {
            XCTAssertNil(ChatChart.parse(bad), bad)
        }
    }

    func testMarkdownBlocks() {
        let text = "# Kop\ntekst\n\n- een\n  - [x] twee\n3. drie\n\n> zo\n> is het\n\n| A | B |\n|---|:-:|\n| 1 | a \\| b |\n| 2 |\n\n---\n```grafiek\ntype: bar\nlabels: a, b\nseries: x: 1, 2\n```\n```swift\n# geen kop\n```"
        XCTAssertEqual(TextBlock.all(text), [
            .heading(1, "Kop"), .prose("tekst"), .item("•", 0, "een"), .item("☑", 1, "twee"), .item("3.", 0, "drie"), .quote("zo\nis het"),
            .table([["A", "B"], ["1", "a | b"], ["2", ""]]), .rule,
            .chart(ChatChart(kind: .bar, labels: ["a", "b"], series: [.init(name: "x", values: [1, 2])])), .code(lang: "swift", "# geen kop")
        ])
        // An answer that still comes in never breaks, and no text gets lost.
        XCTAssertEqual(TextBlock.all("```chart\ntype: bar"), [.code(lang: "chart", "type: bar")])
        XCTAssertEqual(TextBlock.all("a | b"), [.prose("a | b")])
        XCTAssertEqual(TextBlock.all("#geen kop\n-geen punt\n2026 jaar"), [.prose("#geen kop\n-geen punt\n2026 jaar")])
        for n in 0..<text.count { _ = TextBlock.all(String(text.prefix(n))) }
    }
}

extension ProtocolTests {
    func testSharedMenu() throws {
        let m = SidebarMenu(order: ["library","library","chats","agents","unknown"], hidden: ["chats","email"])
        XCTAssertEqual(m.visible.first, "library")
        XCTAssertTrue(m.visible.contains("chats"))
        XCTAssertFalse(m.visible.contains("email"))
        XCTAssertEqual(m.parts.count, 18)
        let encoded = try JSONEncoder().encode(AskPayload.saveMenu(m))
        XCTAssertEqual(try JSONDecoder().decode([String:SidebarMenu].self, from: encoded)["save_menu"], m)
        let data = try JSONEncoder().encode(["menu":m])
        XCTAssertEqual(try JSONDecoder().decode(ServerEvent.self, from: data), .menu(m))
        XCTAssertEqual(try JSONDecoder().decode(StartPayload.self, from: data).menu, m)
    }
}
