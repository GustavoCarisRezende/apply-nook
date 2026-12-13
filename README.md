# Apply Nook

[![Check](https://github.com/GustavoCarisRezende/apply-nook/actions/workflows/check.yml/badge.svg?branch=main)](https://github.com/GustavoCarisRezende/apply-nook/actions/workflows/check.yml)

🇧🇷 [Leia em Português (Brasil)](README.pt-BR.md)

**Your job hunt, on your computer.** Apply Nook keeps track of your applications, holds your professional history, and helps you build a resume for each job — by hand or with your AI agent, using only facts you confirmed. Free, open source, no account and no server.

![Home: what is overdue, due today and coming next](docs/images/en-US/home.png)

## From a job posting to a checked PDF

![An application, the resume built for it, the review and the PDF analysis](docs/images/en-US/job-to-pdf.gif)

```mermaid
flowchart LR
    A[Job posting] --> B[Application<br/>description, stages, next action]
    B --> C[Draft resume<br/>facts from your profile]
    C --> D{You review<br/>and approve}
    D -->|adjust| C
    D --> E[PDF<br/>text read back and checked]
    E --> F[Coverage by requirement<br/>no overall score]
```

You can do every step in the app, or ask an AI agent to do the preparation:

> **You:** In Apply Nook, register the job below and build a resume for it. *(pastes the posting)*
>
> **Agent:** Registered with 4 process stages and the listed benefits. I drafted version 1 from your confirmed experience and education. Two requirements have no evidence in your profile: Kubernetes and fluent German. Have you worked with either?
>
> **You:** *(reviews the draft in the app and approves it)*

The agent can prepare; **approving a resume and saving the PDF always happen in the app, by you.**

## What you can do

| Track every application | Keep the whole process in view |
|---|---|
| ![Applications, sorted by next action (light theme)](docs/images/en-US/applications-light.png) | ![An application: posting, stages and details](docs/images/en-US/application.png) |

- Status, process stages, next action with a due date, history of replies and private notes.
- The posting is kept (in Markdown) even after the link expires.

| Build a resume for the job | Review before anything is generated |
|---|---|
| ![Choosing profile facts while seeing the job's requirements](docs/images/en-US/builder.png) | ![Review with what changed, gaps and strengths](docs/images/en-US/review.png) |

- Choose and reorder experience, projects, skills and education; adjust wording without changing your profile.
- **Gaps** and **strengths** for that job, before you approve. A skill that only appears in a list counts as partial.

| Check the PDF | One profile, many resumes |
|---|---|
| ![PDF readability and coverage, requirement by requirement](docs/images/en-US/analysis.png) | ![Professional profile](docs/images/en-US/profile.png) |

- The PDF is one column and its text is read back to confirm that automated screening can read it.
- Coverage is shown requirement by requirement, with the excerpt found. No made-up "ATS score".

| Connect your AI agent | Ready-made requests |
|---|---|
| ![MCP service, connections and permissions](docs/images/en-US/agent.png) | ![Choosing a tip and copying its prompt](docs/images/en-US/tips.gif) |

- Works with Claude Desktop, Claude Code and Codex through a local [MCP](https://modelcontextprotocol.io) service, installed in one click.
- Each connection has its own permissions, which you can change or revoke.

## Your data

- Everything lives in one database file on your computer, with backup and restore in the app.
- The app makes a single connection on its own: it checks GitHub for a new version, and you can turn that off.
- **If you connect an AI agent**, what it is allowed to read may be processed by that agent's provider. It never receives your contact details, private notes, the PDF or where you saved it.

## Install

Download from [Releases](https://github.com/GustavoCarisRezende/apply-nook/releases):

| System | File | Notes |
|---|---|---|
| Linux x64 | `ApplyNook-<version>-x86_64.AppImage` | Make it executable and open it. It adds its own menu entry and icon. |
| Windows x64 | `ApplyNook-<version>-x64-setup.exe` | Per-user install, no administrator. The installer is not signed, so SmartScreen may warn you. |

> **Early version.** Development and testing happen on Linux. Windows is built and unit-tested by CI but has not been tried by hand yet. If there is no release yet, [build from source](docs/en-US/DEVELOPMENT.md).

To look around with sample data, without saving anything:

```bash
# installed on Linux
./ApplyNook-<version>-x86_64.AppImage --memory --demo
# from the source
app/scripts/dev.sh run --memory --demo
```

```powershell
# installed on Windows (PowerShell)
& "$env:LOCALAPPDATA\Programs\Apply Nook\apply-nook.exe" --memory --demo
```

The interface is available in English and Portuguese, in dark and light themes. *Screenshots use fictional data; the sample postings and texts are in Portuguese.*

## Documentation

- [User guide](docs/en-US/USER_GUIDE.md) · [How it works: rules and decisions](docs/en-US/HOW_IT_WORKS.md) · [AI agents and MCP](docs/en-US/MCP.md)
- [Development and architecture](docs/en-US/DEVELOPMENT.md) · [Releasing](docs/en-US/RELEASING.md) · [Contributing](CONTRIBUTING.md)
- [Documentation index](docs/README.md) · [Design record (in Portuguese)](docs/planning/README.md)

## For AI agents contributing to this repository

Start with [AGENTS.md](AGENTS.md).

## License

[Apache-2.0](LICENSE). Made with [Slint](https://slint.dev). PDFs are produced with [Typst](https://typst.app).
