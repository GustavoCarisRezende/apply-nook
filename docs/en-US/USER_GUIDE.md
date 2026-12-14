# User guide

[Português (Brasil)](../pt-BR/USER_GUIDE.md) · [Index](README.md)

## First run

The first time you open Apply Nook, a short welcome offers to install the local MCP service and connect an AI agent. You can skip it and do it later under **Agent & MCP**: everything in the app works without an agent.

## From a posting to a PDF

1. **Register the job.** Use **Quick add** on Home (role and company are enough) or ask your agent with the posting text. Ticking **I already sent my resume** records an application that is already under way.
2. **Keep the posting.** Paste the description in the application. It stays available after the link expires, and it is what your resume is compared with.
3. **Fill your profile** once: experience, education, projects, skills and so on. Link each skill to the experience or project that shows it.
4. **Build the resume.** In the application, **Create resume for this job**. Pick and order the items; the panel shows which requirements your selection covers and which are gaps. Then **Save draft**.
5. **Review and approve.** The review shows what changed since the previous version, the gaps, the strengths and the job. **Approve version** when you are satisfied.
6. **Generate and analyse.** The app generates the PDF, reads its text back and reports readability and coverage by requirement.
7. **Download** the PDF to a folder you choose, then record how and when you sent it.

## Screens

| Screen | What it is for |
|---|---|
| **Home** | Overdue actions, what is due today and in the next 7 days, submissions still to document, charts and quick add |
| **Notifications** | What agents asked for and results of the PDFs they requested. Nothing changes until you decide there. |
| **Applications** | All active applications, filtered by status or by next action |
| **Application** | **Job** tab: description, process stages, details. **Resume and history** tab: versions, submissions, notes, history |
| **Professional profile** | The facts resumes are built from, in tabs |
| **Archived** | Applications taken out of the list, with their history |
| **Usage tips** | Ready-made requests to copy into your agent |
| **Agent & MCP** | The local service, connections, permissions and the generation queue |
| **Settings** | Language, theme, updates, and backup and restore |

## Applications

- Status: **Saved → Preparing → Submitted → In process → Offer → Closed** (with a reason).
- **Process stages** are a list of your own for each job, completed in order and shown as X/Y.
- A **next action** with a date is what puts an application on Home.
- Editing the description keeps the previous versions in the database, but no screen shows them yet.
- **Archive** hides an application and keeps its history; **Restore** brings it back. Deleting asks for confirmation and removes its data; PDFs you saved stay where you saved them.
- The first downloadable PDF of an active application records a **presumed submission** and moves it to *Submitted*. Confirm the details or discard it.

## Writing text

Job descriptions, activities and project descriptions accept a small Markdown: `**bold**`, `*italic*`, `- ` for a list item and `1. ` for a numbered list, with **Edit** and **Preview** tabs.

A line is a list item **only** when it starts with `- ` (or `1. `). Bold and italic show in the app; the PDF prints the words without them.

## Your data

- Linux: `~/.local/share/apply-nook/`. Windows: `%APPDATA%\apply-nook\`. The `APPLY_NOOK_DATA_DIR` variable changes it.
- **Settings → Backup & restore** writes one file with everything, and restores it after checking it. Keep a copy outside the computer.
- If the app cannot open the data (a damaged file, or one written by a newer version), it says why and where the file is.
- **Settings → Backup & restore → Restore factory defaults** erases all data on this computer and opens the welcome again; it can make a copy first. The copies made before updates are erased too. Exported backups and PDFs you saved stay.
- A newer version of the app may update the database, after which older versions can no longer open it. Before updating it, the app saves a copy in the same folder, `apply-nook-before-update-v<number>.db` (the number is the version of the database format). If the copy cannot be made (disk full, for example), nothing is updated and the app says it could not open the data. The three most recent copies are kept, one per version of the format. They stay on this computer, so keep an exported backup elsewhere too.
- To go back to one of those copies, if an update went wrong:
  1. Close the app and your agents, and stop the MCP service: **Agent & MCP → Disable the service**, or, if the app does not open, `systemctl --user stop apply-nook-mcp.service` on Linux, or end `apply-nook-mcp.exe` in the Task Manager on Windows.
  2. Move `apply-nook.db`, `apply-nook.db-wal` and `apply-nook.db-shm` (those that exist) to another folder.
  3. In the data folder, duplicate the `apply-nook-before-update-v<number>.db` you want and name the duplicate `apply-nook.db`, so the copy itself stays.
  4. Open the version of the app you used before the update (a newer one updates the database again). What you recorded after the update is not in the copy.
- To try the app without touching your data, start it with `--memory --demo`. The MCP service of the computer is left alone in this mode.
  - Linux: `./ApplyNook-<version>-x86_64.AppImage --memory --demo`
  - Windows (PowerShell): `& "$env:LOCALAPPDATA\Programs\Apply Nook\apply-nook.exe" --memory --demo`
  - From the source: `app/scripts/dev.sh run --memory --demo`

## Updates

When it opens, the installed app checks GitHub for a newer version and, if there is one, shows a note with the link to the download page. Nothing is downloaded or installed. You can turn the check off in **Settings**.
