---
type: change
title: Add initial requirements and agent guidelines
description: Defines the accepted v0.1.0 requirements for Molasses and the conventions coding agents follow in this repository.
tags: [requirements, documentation, agents]
status: stable
generated:
  at: 2026-12-18T13:53:05-05:00
  by: claude-opus-5-5
---

# Summary
Added `docs/REQUIREMENTS.md` (status Accepted, version 0.1.0) and `AGENTS.md`.

# What changed
- `docs/REQUIREMENTS.md`: problem statement, terminology (Phases, Break, Slowdown, Postpone, Skip, Exempt Activity, Incidental Input, History), the User persona, 12 prioritized goals (G-001 to G-012), 8 non-goals with accepted risks, 23 functional requirements (R-001 to R-023) and 9 non-functional requirements (NFR-001 to NFR-009) covering safety, privacy, performance and accessibility, each traced to goals with testable acceptance criteria.
- `AGENTS.md`: file-format, architectural, documentation, linting and testing rules for coding agents.

# Why
Molasses slows keyboard and pointer input to enforce breaks, which risks lost work, privacy exposure and accessibility regressions if behavior is ambiguous. Fixing terminology, safety limits (input is never fully blocked, normal input returns on crash) and measurable acceptance criteria before implementation gives design and tests a single, traceable source of truth. `AGENTS.md` keeps agent-generated code and documentation consistent with those principles.
