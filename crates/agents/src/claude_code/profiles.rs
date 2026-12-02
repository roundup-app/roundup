//! The tools and instructions each lean Role receives.

use super::Role;

/// F2, M11: the only tools a Door is started with; `ToolSearch` is there because its Brief tells it to load the deferred roundup tools with it, and `Skill` because its Brief tells it to run `hope:intent` on each ask (LC14), and `AskUserQuestion` because the user answers the Door's questions natively in its Terminal (A3564a). `Bash` and `Agent` are there (LC25). Every other built-in is absent; the MCP servers' tools stay (F1).
pub const DOOR_TOOLS: &str =
    "Read,Grep,Glob,Bash,Write,Edit,Agent,ToolSearch,Skill,AskUserQuestion";

/// M2219: a Door's tools with no roundup server; its Brief no longer tells it to load tools, so `ToolSearch` goes.
pub const DOOR_TOOLS_NO_MCP: &str = "Read,Grep,Glob,Bash,Write,Edit,Agent,Skill,AskUserQuestion";

/// LC1: a scout's tools; it reads, searches and saves memory; `Bash` searches a repository.
pub const SCOUT_TOOLS: &str = "Read,Grep,Glob,Write,Edit,Bash,ToolSearch,AskUserQuestion";

/// M2219 for a scout.
pub const SCOUT_TOOLS_NO_MCP: &str = "Read,Grep,Glob,Write,Edit,Bash,AskUserQuestion";

/// CC3: a worker's tools, the built-ins its work uses; `ToolSearch` is there for the deferred roundup tools.
pub const WORKER_TOOLS: &str = "Read,Grep,Glob,Bash,Write,Edit,NotebookEdit,Agent,ToolSearch,Skill,AskUserQuestion,TodoWrite,WebFetch,WebSearch";

/// CC3: a worker's tools with no roundup server.
pub const WORKER_TOOLS_NO_MCP: &str = "Read,Grep,Glob,Bash,Write,Edit,NotebookEdit,Agent,Skill,AskUserQuestion,TodoWrite,WebFetch,WebSearch";

/// LC1: what a Role's child starts with, on top of the user's setup (LC2).
pub struct Profile {
    /// `--tools` with roundup's MCP server and without it; `None` is every tool (CC3: a user-started Agent never reads its row).
    pub tools: Option<(&'static str, &'static str)>,
    /// The bundled plugins passed with `--plugin-dir`, by name (LC5, LC14).
    pub bundled_plugins: &'static [&'static str],
}

static DOOR: Profile = Profile {
    tools: Some((DOOR_TOOLS, DOOR_TOOLS_NO_MCP)),
    // A41: a `/command` sent to a Door runs there.
    bundled_plugins: &["hope", "hunch", "hold", "roundup"],
};

static SCOUT: Profile = Profile {
    tools: Some((SCOUT_TOOLS, SCOUT_TOOLS_NO_MCP)),
    bundled_plugins: &["hope", "hunch", "hold", "roundup"],
};

static AGENT: Profile = Profile {
    tools: Some((WORKER_TOOLS, WORKER_TOOLS_NO_MCP)),
    bundled_plugins: &["hope", "hunch", "hold", "roundup"],
};

/// LC1: the one table of launch profiles, a row for each lean Role.
pub const PROFILES: [(Role, &Profile); 3] = [
    (Role::Door, &DOOR),
    (Role::Scout, &SCOUT),
    (Role::Agent, &AGENT),
];

/// LC1: `role`'s row.
pub fn profile(role: Role) -> &'static Profile {
    match role {
        Role::Door => &DOOR,
        Role::Scout => &SCOUT,
        // A Readback launches no Agent, so no profile is ever read for it.
        Role::Agent | Role::Readback => &AGENT,
    }
}
