# AI agents and MCP

[Português (Brasil)](../pt-BR/MCP.md) · [Index](README.md)

Apply Nook talks to AI clients through the [Model Context Protocol](https://modelcontextprotocol.io). Claude Desktop, Claude Code and Codex, running on the same computer, are the supported clients.

## Set up

1. Open **Agent & MCP** and install the local service (one click, no administrator).
2. Choose **Connect** on a client. The app shows what to do:
   - **Claude Code:** `claude mcp add apply-nook -- "<path>/apply-nook-mcp" stdio --token <TOKEN>`
   - **Codex:** `codex mcp add apply-nook -- "<path>/apply-nook-mcp" stdio --token <TOKEN>`
   - **Claude Desktop:** add the `apply-nook` entry shown by the app to its configuration file.
3. Restart the client. The app waits on that screen and tells you when the connection arrives.

The token identifies that connection. Treat it like a password; revoking the connection makes it useless.

## Permissions

A new connection has all five; untick any of them at any time.

| Permission | Lets the agent |
|---|---|
| Read applications | See applications, descriptions, stages, replies, submissions and versions |
| Edit applications | Register and update jobs, stages, replies, next actions and reported submissions |
| Read profile | Query confirmed professional facts and suggest profile changes, which wait for your confirmation |
| Prepare resumes | Save resume drafts from those facts |
| Generate PDF | Request the PDF of an **approved** version (also needs *Edit applications*) |

## Never given to an agent

Contact details, private notes, the PDF itself and where it was saved. An agent cannot approve a version, confirm its own suggestion, grant itself permissions, archive or delete, or change an archived application.

Free texts are filtered before they reach the agent: e-mail addresses, phone numbers and your profile links show as `[protected]`, and an excerpt that still names you is hidden.

- In **the job's own texts** (description, requirements, stages) places are kept, even your city, and an excerpt is hidden only when two parts of your name stand together.
- In **texts about you** (profile, resume wording, replies, comments, next actions) your city is replaced too, and your first name alone hides the excerpt. A surname alone does not.
- A write that carries `[protected]` is refused, so filtered text never replaces what you saved.

What the agent is allowed to read may be processed by its provider, outside your computer.

## Tools

| Stage | Tools |
|---|---|
| Register the job | `list_applications`, `get_application`, `create_application`, `update_application`, `get_intake_request`, `propose_intake_resolution` |
| Prepare the resume | `query_profile`, `get_profile_review`, `suggest_profile_skill`, `suggest_profile_evidence`, `suggest_profile_aliases`, `suggest_profile_bullets`, `suggest_profile_project`, `save_resume_draft` |
| Wait for the person | `wait_for_batch`, `get_current_revision` |
| PDF and analysis | `request_pdf_generation`, `get_generation`, `get_analysis` |

Answers carry a `workflow` block with the stage (register, prepare, approval, pdf, adjust, done), who is waiting (agent, person or service), the next step and what is missing. A tool used out of stage still works, with guidance; writes keep their permission, version and approval checks.

Suggestions about the profile arrive in **Notifications** and only enter the profile if you confirm them.

## The service

The service processes the PDF queue with the app closed. Its programs are copied to `<data folder>/bin` and started with your session: a `systemd --user` unit (`apply-nook-mcp.service`) or an autostart entry on Linux, a logon task (`ApplyNookMcp`) on Windows. The app keeps those copies up to date when it opens. Disabling the service cancels pending generations.

The server can be checked without a client: `python3 app/scripts/smoke-mcp.py <path to apply-nook-mcp>`.
