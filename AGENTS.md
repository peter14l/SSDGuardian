\# SSD Guardian - Repository Instructions



\## Core engineering principles



\- Build a real Windows application, not a mockup.

\- Prioritize low RAM, low CPU and minimal disk writes.

\- Rust owns the monitoring and optimization engine.

\- C# / WinUI 3 owns the desktop UI.

\- SQLite is the local persistence layer.

\- Keep the product offline-first.



\## Development rules



1\. Read MASTER\_BUILD\_PROMPT.md before starting work.

2\. Read docs/PROGRESS.md before resuming work.

3\. Never repeat completed phases without a reason.

4\. Test every meaningful implementation.

5\. Update documentation alongside code.

6\. Never fabricate storage or health statistics.

7\. Never perform destructive optimization without authorization.

8\. Keep monitoring buffers and database retention bounded.

9\. Avoid unnecessary dependencies.

10\. Preserve the supplied Google Stitch design language.



\## Code quality



\- Use clear naming and modular architecture.

\- Handle errors explicitly.

\- Avoid blocking the UI thread.

\- Document unsafe Rust.

\- Document native interop contracts.

\- Include edge-case tests.

\- Keep logs bounded.

\- Never silently ignore failed operations.



\## Git discipline



\- Inspect git status before modifying files.

\- Never discard user changes.

\- Use meaningful commit messages if Git commits are appropriate.

\- Do not commit secrets, generated binaries or local machine configuration.



\## Completion



A feature is complete only when implemented, tested and documented.



Do not report a phase as complete merely because its files exist.

