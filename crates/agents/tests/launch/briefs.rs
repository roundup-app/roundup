use super::*;

#[test]
fn e9_two_agents_of_one_role_get_equal_brief_bytes() {
    let s = setup();
    assert_eq!(
        brief(&s, "7013", Role::Agent),
        brief(&s, "7014", Role::Agent)
    );
    assert_eq!(brief(&s, "7013", Role::Door), brief(&s, "7014", Role::Door));
    assert_eq!(
        brief(&s, "7013", Role::Scout),
        brief(&s, "7014", Role::Scout)
    );
}

#[test]
fn e9_the_brief_holds_no_id() {
    let s = setup();
    let text = brief(&s, "7013", Role::Agent);
    assert!(!text.contains("7013") && !text.contains("Agent id"));
    assert!(text.contains("Context you get at start"));
}

#[test]
fn e1_the_brief_names_the_tools_and_holds_nothing_mutable() {
    let s = setup();
    let text = brief(&s, "7", Role::Agent);
    assert!(!text.contains("Agent id is 7"));
    assert!(text.contains("supervises you"));
    for tool in [
        "todo_create",
        "todo_update",
        "pad_write",
        "pad_append",
        "message_send",
        "agent_context",
    ] {
        assert!(text.contains(&format!("`{tool}`")), "{tool}");
    }
    assert!(text.contains("`agent_spawn`"), "agent_spawn");
    assert!(!text.contains(&s.cwd.to_string_lossy().into_owned()));
}

#[test]
fn e1_the_flag_adds_to_the_argv_and_leaves_the_users_files_alone() {
    let s = setup();
    std::fs::write(s.cwd.join("CLAUDE.md"), "mine").unwrap();
    for role in [Role::Agent, Role::Door] {
        let argv = s.prepare_as("7", role).unwrap();
        assert_eq!(argv[..5], s.prepare_as("7", role).unwrap()[..5]);
        assert_eq!(
            std::fs::read_to_string(s.cwd.join("CLAUDE.md")).unwrap(),
            "mine"
        );
        assert!(!s.cwd.join(".claude").exists());
    }
}

#[test]
fn b24_only_a_door_brief_carries_the_role_guidance() {
    let s = setup();
    let door = brief(&s, "7", Role::Door);
    let agent = brief(&s, "8", Role::Agent);
    assert!(door.contains("coordinating Door"));
    assert!(door.contains("follow the Asking rules below"));
    assert!(door.contains("Report the outcome directly in your Terminal"));
    // B4699c permits block-reporting guidance, but no coordinating-role instructions.
    assert!(
        agent
            .lines()
            .filter(|line| !line.starts_with("- `"))
            .all(|line| !line.contains("Door")
                || line.starts_with("If your Context names a coordinating Agent"))
    );
    assert!(!agent.contains("Your role"));
}

#[test]
fn f8_the_door_brief_delegates_and_uses_its_terminal() {
    let s = setup();
    let text = brief(&s, "7", Role::Door);
    let role = text.split("## Your role").nth(1).unwrap();
    for instruction in [
        "The user types to you in your own Terminal",
        "Delegate implementation to children with `agent_spawn`",
        "You open and write to no Terminal",
        "Report the outcome directly in your Terminal",
        "follow the Asking rules below",
        "`order`",
        "`prompt`",
        "You write orders only for the Agents you spawn",
    ] {
        assert!(role.contains(instruction), "missing {instruction}: {role}");
    }
    assert!(!text.contains("Thread"));
    assert!(!text.contains("`message_send` to `you`"));
    assert!(!role.contains("only through `terminal_spawn`"));
    let messaging = text
        .lines()
        .find(|line| line.starts_with("`message_send`:"))
        .unwrap();
    assert!(!messaging.contains("another Agent or the user"));
    assert!(messaging.contains("speak to the user directly in your own Terminal"));
}

#[test]
fn f8_each_brief_terminal_description_states_the_bubble_rule() {
    let s = setup();
    let door = brief(&s, "7", Role::Door);
    for tool in ["agent_run", "terminal_spawn", "terminal_open"] {
        assert!(
            !door.contains(&format!("- `{tool}`:")),
            "M16: the Door has {tool}"
        );
    }
    for role in [Role::Agent] {
        let text = brief(&s, "7", role);
        for tool in ["agent_run", "terminal_spawn", "terminal_open"] {
            let prefix = format!("- `{tool}`:");
            let entry = text.lines().find(|line| line.starts_with(&prefix)).unwrap();
            for rule in [
                "use your own tools for commands",
                "open a Bubble only when the user needs to see its output or will interactively type into it",
                "Routine builds, tests and inspection use your own tools",
            ] {
                assert!(entry.contains(rule), "{tool} missing {rule}: {entry}");
            }
        }
    }
}

#[test]
fn a28_a_doors_brief_says_to_name_each_child() {
    let s = setup();
    assert!(brief(&s, "7", Role::Door).contains("Give each child a `name` after its task."));
}

#[test]
fn f3_every_brief_names_agent_spawn_and_only_a_doors_says_it_opens_no_terminal() {
    let s = setup();

    let door = brief(&s, "7", Role::Door);
    let agent = brief(&s, "8", Role::Agent);

    assert!(door.contains("`agent_spawn`:"));
    assert!(door.contains("`message_send`"));
    assert!(door.contains("You open and write to no Terminal"));
    assert!(agent.contains("- `agent_spawn`:"));
    assert!(!agent.contains("You open and write to no Terminal"));
}

#[test]
fn b4699a_the_door_brief_delegates_shaping_to_one_child() {
    let text = brief(&setup(), "7", Role::Door);
    assert!(text.contains("When the user asks to shape an ask, spawn exactly one shaping child under yourself in this Workstream with `agent_spawn`, then direct the user to that child's Terminal to shape it there; do not shape inline or call `rail_createWorkstream` or `rail_startDoor` for this request."));
}

#[test]
fn b4699b_the_door_brief_forbids_reasking_for_authorized_actions() {
    let text = brief(&setup(), "7", Role::Door);
    assert!(text.contains("Never add a child limit asking the user to approve an action they already authorized, such as asking before each `gh issue create`. Preserve their actual limits and the vendor's permission mechanism."));
}

#[test]
fn e3_workstream_guidance_precedes_tools() {
    let s = setup();
    for mcp in [true, false] {
        for role in [Role::Door, Role::Agent, Role::Scout] {
            s.launcher()
                .prepare_on(&agents::claude_code::Request {
                    folders: folders(&s.dir),
                    id: "7",
                    attempt: "1",
                    cwd: &s.cwd,
                    resume: None,
                    role,
                    facts: &agents::claude_code::LaunchFacts {
                        mcp_off: !mcp,
                        ..Default::default()
                    },
                })
                .unwrap();
            let text = std::fs::read_to_string(s.dir.join("agents/7.brief.md")).unwrap();
            let catalogue = text
                .find(if mcp { "## Tools" } else { "## Commands" })
                .unwrap();
            let guidance = text.find("## Working in a Workstream");
            if role != Role::Door {
                assert!(
                    guidance.is_none(),
                    "membership belongs in start Context: {role:?}"
                );
                continue;
            }
            assert!(guidance.unwrap() < catalogue);
            for rule in [
                "Before starting a task",
                "two or more steps",
                "before editing files, running repairs or delegating work",
                "at least two saved roundup task Todos",
                "even when the user did not ask",
                "As each outcome lands",
                "do not defer completion until handoff",
                "before arranging a wait or handing off",
                "A plan in prose or a vendor task list does not replace",
                "end your turn",
                "never poll",
                "user moves win",
            ] {
                assert!(text[..catalogue].contains(rule), "missing {rule}");
            }
            let entries = text[catalogue..].split("\n\n").nth(2).unwrap();
            assert!(!entries.is_empty());
            for entry in entries.lines() {
                assert!(
                    entry.starts_with("- `") || entry.starts_with("`"),
                    "one physical line per tool: {entry}"
                );
                assert!(
                    entry.split_whitespace().count() <= 25,
                    "catalogue entry exceeds 24 words (excluding bullet): {entry}"
                );
            }
            if mcp {
                assert!(
                    text.contains("ToolSearch") && text.contains("select:mcp__roundup__<name>,…")
                );
                assert!(text.contains(
                    "Load `agent_context`, `message_list` and `agent_digest` together first."
                ));
                assert!(!text.contains("Load every tool"));
            } else {
                assert!(text.contains("rup help"));
            }
        }
    }
}

#[test]
fn b5168e_the_door_brief_names_the_tools_and_the_ask_once_rule() {
    let text = brief(&setup(), "7", Role::Door);
    for tool in [
        "github_pr_get",
        "github_issue_get",
        "github_pr_set_body",
        "github_pr_ready",
        "github_pr_auto_merge",
    ] {
        assert!(text.contains(&format!("`{tool}`: ")), "{tool}");
    }
    assert!(text.contains("never ask the user to run `gh` for it"));
    assert!(text.contains("you do not restate it unless something changed since you made it"));
}

#[test]
fn b5168g_no_coordinator_brief_asks_the_user_to_run_a_covered_gh_command() {
    let s = setup();
    for role in [Role::Door, Role::Agent] {
        let text = brief(&s, "7", role);
        for command in [
            "gh pr view",
            "gh pr edit",
            "gh pr ready",
            "gh pr merge --auto",
            "gh issue view",
        ] {
            assert!(!text.contains(command), "{command}");
        }
    }
}

#[test]
fn b4699c_each_brief_routes_child_blocks_to_the_door() {
    for role in [Role::Door, Role::Agent, Role::Scout] {
        let text = brief(&setup(), "7", role);
        assert!(text.contains("If you cannot proceed within your order, report the block and the choice needed to that coordinator."));
        if role == Role::Door {
            assert!(
                text.contains(
                    "Include in child orders: send every question and block to this Door"
                )
            );
        }
    }
}

#[test]
fn e5562a_brief_teaches_pad_colour() {
    let s = setup();
    for role in [Role::Agent, Role::Door, Role::Scout] {
        let delivered = brief(&s, "5562", role);
        for example in [
            "> [!NOTE]",
            "> [!TIP]",
            "> [!IMPORTANT]",
            "> [!WARNING]",
            "> [!CAUTION]",
            "sparingly",
            "<span data-pad-color=\"blue\">text</span>",
            "<mark>text</mark>",
            "fenced-code language labels",
        ] {
            assert!(delivered.contains(example), "missing {example} in {role:?}");
        }
    }
}

#[test]
fn u5531d_door_brief_explains_internal_helpers() {
    let s = setup();
    let text = brief(&s, "7013", Role::Door);
    for clause in [
        "agent_set_visibility",
        "agent_spawn",
        "shown",
        "default",
        "scout",
        "one-step writer",
        "both ways",
        "directly",
        "internal disclosure",
        "Attention returns",
    ] {
        assert!(text.contains(clause), "missing {clause}");
    }
    assert!(!brief(&s, "7014", Role::Agent).contains("agent_set_visibility"));
}

#[test]
fn dcl7_the_door_brief_names_roles_and_reconciliation() {
    let s = setup();
    let door = brief(&s, "7", Role::Door);
    for needle in [
        "Give every child a `role`",
        "reconcile them before you end your turn",
        "a Consult rests until you ask it something",
        "resume only the Jobs you need",
    ] {
        assert!(door.contains(needle), "{needle}");
    }
    assert!(!brief(&s, "8", Role::Agent).contains("Give every child a `role`"));
}

#[test]
fn cc3_the_brief_lists_no_deferred_tools() {
    let s = setup();
    let door = brief(&s, "7", Role::Door);
    assert!(!door.lines().any(|line| line.starts_with("- `")), "{door}");
    assert!(
        !door.contains("`deliverable_list`"),
        "a tool with no rule is tool search's to list"
    );
    assert!(door.contains("`agent_wake`:"), "a rule stays in prose");
    assert!(brief(&s, "7", Role::Agent).contains("- `deliverable_list`:"));
}

#[test]
fn a8646c_the_brief_tells_the_parent_to_check_each_report() {
    let s = setup();
    for role in [Role::Door, Role::Agent] {
        let text = brief(&s, "7", role);
        for instruction in [
            "call `agent_check_report` once with a verdict per pin fact before you accept the report or pass it on",
            "builds something the pin lists as passed over",
            "departs from the approved draft",
            "contradicts a pinned fact",
            "never to the user",
        ] {
            assert!(text.contains(instruction), "{role:?} missing {instruction}");
        }
    }
}

#[test]
fn a8646c_the_brief_names_the_clash_question_in_order() {
    let s = setup();
    let text = brief(&s, "7", Role::Door);
    let at = |part: &str| text.find(part).unwrap_or_else(|| panic!("missing {part}"));
    let order = [
        "record `clashed` and ask once, whom `agent_context` names under `ask`",
        "`Pin fact <n> and <the check> cannot both hold`",
        "the user's pick word for word with its date",
        "the conflict in one line",
        "the draft's link from the pin",
        "keep the pick or take the check",
        "never an image",
    ];
    assert!(order.windows(2).all(|pair| at(pair[0]) < at(pair[1])));
}

#[test]
fn sc14_the_brief_tells_an_agent_to_link_a_broken_rule_and_answer_why() {
    let s = setup();
    for role in [Role::Agent, Role::Door] {
        let text = brief(&s, "7", role);
        let line = text
            .lines()
            .find(|l| l.starts_with("Statecharts:"))
            .expect("the brief holds a statechart line");
        for word in [
            "When a rule breaks, link the Pad",
            "the user can replay the break and ask why",
            "when a message asks why a state breaks a rule or can be reached, answer about that path",
        ] {
            assert!(line.contains(word), "{word}");
        }
    }
}
