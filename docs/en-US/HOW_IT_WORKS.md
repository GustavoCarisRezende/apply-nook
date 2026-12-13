# How it works: rules and decisions

[Português (Brasil)](../pt-BR/HOW_IT_WORKS.md) · [Index](README.md)

## Principles

- **The profile is the source of truth.** A resume only states what the profile says. Neither the app nor an agent invents dates, seniority, certifications, results or technologies; a requirement with no basis stays a visible gap.
- **The person decides.** Approving a resume, saving a PDF, confirming a suggestion and granting permissions happen only in the app.
- **Agents get filtered text.** Contact data never reaches them, and what was hidden cannot be written back ([details](MCP.md)).
- **Local first.** No account, no server. The data is one SQLite file.
- **No scores.** Matching is shown requirement by requirement with the excerpt that supports it.

## Applications

- Role and company are the only required fields.
- A possible duplicate (same link, or same role and company) asks for a decision before creating another one.
- Editing the description keeps the previous version. Changing **only the formatting** (same words, same requirements read) keeps the version and the approvals.
- Status changes, completed stages, replies and submissions go to the history, with who did them.

## Resume versions and approval

- Each application has its own versions. An approval freezes the selected profile content, the language, the layout and the description version.
- Editing the draft, the description, or a profile item **that the version uses** withdraws the approval for new requests. Other profile changes keep it.
- A generation already requested finishes with the approved copy, even if the sources change meanwhile.
- A newer version does not erase older ones: they stay in the history.

## The PDF

- One column, selectable text, contact details in the body, no tables, text boxes or icons in place of words.
- A line of activities gets a bullet only when it was written with `- `.
- After generating, the text is extracted from the same bytes and compared with what should be there. This is the **legibility** check: proven loss of content blocks the download until fixed; an inconclusive check allows downloading with a warning.
- The promise is a PDF that passes these documented checks. No tool can guarantee every screening system reads every PDF.

## Coverage of the job

Requirements are read from the description (required, nice to have, minimum years) and searched in the text extracted from the PDF, when job and resume are in the same language (`pt-BR` or `en-US`).

| Result | Meaning |
|---|---|
| Covered | The text meets the condition. In “Java or Kotlin”, one is enough. |
| Partial | Met in part. A skill that only appears in the skills list, with no experience or project describing it, is partial. |
| Missing from the PDF | No positive evidence. “No AWS experience” is not evidence. |
| Needs review | Ambiguous, outside the comparator's rules, or not enough to decide (for example, a duration that cannot be computed). |

Related technologies are only suggested when the profile confirms them (Java for a Spring Boot job); otherwise they are questions for the person.

## Submissions

The first downloadable PDF of the current version of an active application records a **presumed** submission and moves *Saved* or *Preparing* to *Submitted*. The person can document it (date, channel, file) or discard it; discarding restores the previous status when the presumption was its only cause.

## Decisions worth knowing

| Decision | Why |
|---|---|
| Native interface in Rust with Slint, not a WebView | Same look on Windows and Linux, lower memory use |
| PDF produced by a separate helper with embedded Typst | Keeps the app and the service light; the same input gives the same bytes |
| The background service is separate and optional | An agent can request a PDF with the app closed |
| New agent connections start with all five permissions | Chosen for a smoother first use; each one can be unticked at any time |
| Updates only notify | No automatic replacement of programs; the only outgoing connection can be turned off |

The original specification, with acceptance scenarios, is in [`docs/planning`](../planning/README.md) (Portuguese).
