//! MONO42 Studio MCP 서버 (로드맵 4단계). 설계: `docs/00-handoff.md` 5.5절.
//!
//! 제공할 도구 이름. 실제 구현(JSON-RPC · stdio/HTTP 전송)은 4단계에서.

/// Studio 가 Claude Code / Claude 데스크톱에 내보낼 MCP 도구 목록.
pub const TOOLS: &[&str] = &[
    "project.read",
    "project.write",
    "assets.check",
    "sim.run",
    "sim.screenshot",
    "sim.log",
    "sim.budget",
    "sim.explore",
    "device.push_run",
];
