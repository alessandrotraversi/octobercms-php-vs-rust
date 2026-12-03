# Pending skill updates

Remote tools cannot write `.claude/`. When an ADR changes a skill, the updated file is staged here and
applied from a local session:

```bash
cp docs/adr/skill-updates/october-rs-arch.SKILL.md .claude/skills/october-rs-arch/SKILL.md
cp docs/adr/skill-updates/platform-engineer.agent.md .claude/agents/platform-engineer.md
```

| File | ADR | Change |
| --- | --- | --- |
| `october-rs-arch.SKILL.md` | 0016 | Workspace paths under `rust/`; gates through `scripts/gates.sh` |
| `platform-engineer.agent.md` | 0018–0020 | New agent: local k3d cluster, images, E2E and benchmark |

Delete the staged file after applying it.
