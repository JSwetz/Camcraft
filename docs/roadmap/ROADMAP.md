<!-- Written from roadmap.toml by a tool. Edit the TOML, not this file. -->

# CamCraft roadmap

Each cut has a label, such as `v0.35.0`, on its issues and pull requests, and the label decides what is in it. Each cut is divided into merge trains, planned ahead: they are its order of work, and `Train 35-01` merges before `Train 35-02`. A pull request that is not ready does not hold its train, it goes with a later one. No entry stands before an open one that it needs, and pull requests that collide are not in the same train, except where its name says `in this order`: those merge one by one. The issue numbers of each train are in [roadmap.toml](roadmap.toml), the reasons in [DECISIONS.md](DECISIONS.md), and what is good enough for each subject in [SUBJECTS.md](SUBJECTS.md). An open P1 or P2 is always picked first.

| Cut | Status | Entries | What it brings |
|---|---|---|---|
| [Cut 0.35.0](https://github.com/NeoTech/Camcraft/issues?q=label%3Av0.35.0) | active | 267 | The open P1 and P2 defects, the pull requests that are already written, the P3 defects of wrong paths and missed checks, and 2D Contour complete on Pathplanner V2. |
| [Cut 0.36.0](https://github.com/NeoTech/Camcraft/issues?q=label%3Av0.36.0) | next | 188 | Pathplanner V2 for all 2D operations (2D Pocket, 2D Adaptive, 2D Offset and the other kinds), the P2 and P3 defects that are left, and safe G-code for the common controls. The defects of the old path planner are one group: what V2 replaces can be closed. |
| [Cut 0.37.0](https://github.com/NeoTech/Camcraft/issues?q=label%3Av0.37.0) | later | 182 | Simulation and verify, import, setup and workspace, 3D quality, one command path for the app (Session API), and Pathplanner V2 for drilling, probing and sheet profiles. |
| [Cut 0.38.0](https://github.com/NeoTech/Camcraft/issues?q=label%3Av0.38.0) | later | 170 | Pathplanner V2 for turning, 3D Finish, EDM and multi-axis, then turning and mill-turn, sheet cutting and nesting, multi-axis, MCP, build and process. |

## Cut 0.35.0

Safety first, then the work that is already written, so that the number of open pull requests goes down.

- Train 35-01 (safety): P1: unsafe or wrong output [simulation, other, turning, 2D, G-code] (15)
- Train 35-02 (safety): P1: unsafe or wrong output [simulation, 2D, G-code] (19)
- Train 35-03 (safety): P1: unsafe or wrong output [simulation, 2D, multi-axis] (13)
- Train 35-04 (safety): P1: unsafe or wrong output [simulation, G-code, 3D, 2D, other, multi-axis] (15)
- Train 35-05 (safety): P1: unsafe or wrong output [2D, other, simulation] (9)
- Train 35-06 (safety): P2: main broken, or a regression with no workaround [simulation, G-code, multi-axis, 2D, other] (10)
- Train 35-07 (safety): P2: main broken, or a regression with no workaround [2D, simulation] (4)
- Train 35-08: P2: main broken, or a regression with no workaround [build] (3)
- Train 35-09 (safety): Open pull requests [simulation] (8)
- Train 35-10 (safety): Open pull requests [simulation, G-code, multi-axis] (8)
- Train 35-11 (safety): Open pull requests [multi-axis, 3D, G-code] (8)
- Train 35-12 (safety): Open pull requests [2D] (8)
- Train 35-13 (safety): Open pull requests [2D] (8)
- Train 35-14 (safety): Open pull requests [2D] (7)
- Train 35-15 (safety): Open pull requests [2D] (8)
- Train 35-16: The next UI pages, in this order: setup, vise, speeds and feeds, card groups [app] (7)
- Train 35-17: Open pull requests [app, MCP, build] (13)
- Train 35-18: Open pull requests [other, app] (11)
- Train 35-19: Open pull requests [other] (10)
- Train 35-20 (safety): Bugs without a pull request: wrong path, missed check, stale result [simulation] (8)
- Train 35-21 (safety): Bugs without a pull request: wrong path, missed check, stale result [simulation, G-code] (7)
- Train 35-22 (safety): Bugs without a pull request: wrong path, missed check, stale result [2D] (8)
- Train 35-23 (safety): Bugs without a pull request: wrong path, missed check, stale result [2D] (4)
- Train 35-24 (safety): Bugs without a pull request: a correct job is refused, does not end, or cannot be set up [simulation] (7)
- Train 35-25 (safety): Bugs without a pull request: a correct job is refused, does not end, or cannot be set up [G-code, multi-axis, 3D, 2D] (7)
- Train 35-26 (safety): Bugs without a pull request: a correct job is refused, does not end, or cannot be set up [2D] (3)
- Train 35-27: Bugs without a pull request: a correct job is refused, does not end, or cannot be set up [app, MCP] (7)
- Train 35-28 (safety): V2 path planner: complete 2D Contour [2D] (4)
- Train 35-29 (safety): Added after the plan [simulation, other] (13)
- Train 35-30: Added after the plan [other, simulation] (12)
- Train 35-31 (safety): Added after the plan [G-code] (2)
- Train 35-32: Added after the plan [other] (1)

## Cut 0.36.0

The 2D operations are the most used ones, and V2 (#4023) blocks the 3D, turning and multi-axis work.

- Train 36-01 (safety): V2 path planner: 2D Pocket, 2D Adaptive, 2D Offset and the other 2D kinds (steps 1 to 5) [2D, G-code, 3D, build] (8)
- Train 36-02 (safety): V2 path planner: 2D Pocket, 2D Adaptive, 2D Offset and the other 2D kinds (steps 1 to 5) [2D] (8)
- Train 36-03 (safety): V2 path planner: 2D Pocket, 2D Adaptive, 2D Offset and the other 2D kinds (steps 1 to 5) [2D] (8)
- Train 36-04 (safety): V2 path planner: 2D Pocket, 2D Adaptive, 2D Offset and the other 2D kinds (steps 1 to 5) [2D] (8)
- Train 36-05 (safety): V2 path planner: 2D Pocket, 2D Adaptive, 2D Offset and the other 2D kinds (steps 1 to 5) [2D] (8)
- Train 36-06 (safety): V2 path planner: 2D Pocket, 2D Adaptive, 2D Offset and the other 2D kinds (steps 1 to 5) [2D] (8)
- Train 36-07 (safety): V2 path planner: 2D Pocket, 2D Adaptive, 2D Offset and the other 2D kinds (steps 1 to 5) [2D, build] (3)
- Train 36-08: V2 path planner: 2D Pocket, 2D Adaptive, 2D Offset and the other 2D kinds (steps 1 to 5) [build] (1)
- Train 36-09 (safety): Safety gaps, other P2 and P3 work [build, 3D, 2D, simulation] (8)
- Train 36-10 (safety): Safety gaps, other P2 and P3 work [simulation] (8)
- Train 36-11 (safety): Safety gaps, other P2 and P3 work [simulation] (8)
- Train 36-12 (safety): Safety gaps, other P2 and P3 work [simulation, G-code, turning, multi-axis] (7)
- Train 36-13 (safety): Safety gaps, other P2 and P3 work [multi-axis, 3D] (8)
- Train 36-14 (safety): Safety gaps, other P2 and P3 work [3D, 2D] (8)
- Train 36-15 (safety): Safety gaps, other P2 and P3 work [2D, geometry] (8)
- Train 36-16: Safety gaps, other P2 and P3 work [app] (11)
- Train 36-17: Safety gaps, other P2 and P3 work [build] (3)
- Train 36-18 (safety): Safe G-code for the common controls [G-code] (8)
- Train 36-19 (safety): Safe G-code for the common controls [G-code] (8)
- Train 36-20 (safety): 2D quality [2D] (8)
- Train 36-21 (safety): 2D quality [2D] (3)
- Train 36-22 (safety): Old path planner: drop what V2 replaces [2D, 3D] (8)
- Train 36-23 (safety): Old path planner: drop what V2 replaces [2D] (8)
- Train 36-24 (safety): Old path planner: drop what V2 replaces [2D] (2)
- Train 36-26: More of the UI of #8719, one by one in this order [app] (9)
- Train 36-27 (safety): Added after the plan [simulation] (12)
- Train 36-28 (safety): Added after the plan [simulation] (1)

## Cut 0.37.0

With correct 2D paths and safe G-code, a user must next be able to trust the simulation and finish a job in the app.

- Train 37-01 (safety): V2 path planner: drilling, probing and sheet profiles (step 6) [2D] (7)
- Train 37-02 (safety): V2 path planner: drilling, probing and sheet profiles (step 6) [2D] (6)
- Train 37-03 (safety): Simulation and verify [simulation, G-code] (8)
- Train 37-04 (safety): Simulation and verify [simulation] (8)
- Train 37-05 (safety): Simulation and verify [simulation] (5)
- Train 37-06: Simulation and verify [MCP] (1)
- Train 37-07 (safety): Import, setup and workspace [simulation, 3D, 2D] (8)
- Train 37-08 (safety): Import, setup and workspace [2D, geometry] (6)
- Train 37-09: Import, setup and workspace [app] (12)
- Train 37-10: Import, setup and workspace [app] (12)
- Train 37-11: Import, setup and workspace [app] (3)
- Train 37-12 (safety): 3D quality [simulation, 3D] (8)
- Train 37-13 (safety): 3D quality [3D] (6)
- Train 37-14 (safety): One command path for the app (Session API) [app, MCP] (5)
- Train 37-15 (safety): Asked for by the maintainer, not on the roadmap yet [simulation, G-code, multi-axis] (8)
- Train 37-16 (safety): Asked for by the maintainer, not on the roadmap yet [2D] (2)
- Train 37-17: Asked for by the maintainer, not on the roadmap yet [app, build, other] (9)
- Train 37-18 (safety): Surface and tooling, not on the roadmap yet [simulation, G-code, 2D] (8)
- Train 37-19 (safety): Surface and tooling, not on the roadmap yet [2D, geometry, 3D] (4)
- Train 37-20: Surface and tooling, not on the roadmap yet [app] (12)
- Train 37-21: Surface and tooling, not on the roadmap yet [app, MCP, build] (12)
- Train 37-22: Surface and tooling, not on the roadmap yet [build] (8)
- Train 37-23: The rest of the UI of #8719, one by one in this order [app] (8)
- Train 37-24: The later UI drafts of #8719, one by one in this order [app] (10)
- Train 37-25: The last UI drafts of #8719, one by one in this order [app] (3)
- Train 37-26 (safety): Added after the plan [G-code] (1)
- Train 37-27: Added after the plan [other, G-code] (1)
- Train 37-28: Added after the plan [other] (1)

## Cut 0.38.0

These need the kernel stages of the cuts before.

- Train 38-01 (safety): V2 path planner: steps 7 to 10 [2D, turning] (8)
- Train 38-02 (safety): V2 path planner: steps 7 to 10 [turning, multi-axis] (8)
- Train 38-03 (safety): V2 path planner: steps 7 to 10 [multi-axis] (8)
- Train 38-04 (safety): V2 path planner: steps 7 to 10 [multi-axis] (8)
- Train 38-05 (safety): V2 path planner: steps 7 to 10 [multi-axis, 3D] (8)
- Train 38-06 (safety): V2 path planner: steps 7 to 10 [3D] (8)
- Train 38-07 (safety): V2 path planner: steps 7 to 10 [3D] (4)
- Train 38-08 (safety): Turning and mill-turn [simulation, G-code, turning] (8)
- Train 38-09 (safety): Turning and mill-turn [turning] (4)
- Train 38-10 (safety): Sheet cutting, nesting and EDM [simulation, G-code, 2D] (8)
- Train 38-11 (safety): Sheet cutting, nesting and EDM [G-code] (8)
- Train 38-12 (safety): Sheet cutting, nesting and EDM [G-code, multi-axis, 2D] (8)
- Train 38-13 (safety): Sheet cutting, nesting and EDM [2D, G-code] (8)
- Train 38-14: Sheet cutting, nesting and EDM [MCP] (1)
- Train 38-15 (safety): Multi-axis [multi-axis, simulation, G-code] (8)
- Train 38-16 (safety): Multi-axis [G-code, multi-axis] (8)
- Train 38-17 (safety): Multi-axis [multi-axis] (7)
- Train 38-18: MCP, build and process [app, MCP] (12)
- Train 38-19: MCP, build and process [MCP, build] (12)
- Train 38-20: MCP, build and process [build] (11)
- Train 38-21: MCP, build and process [build] (12)
- Train 38-22: MCP, build and process [build] (1)
- Train 38-23 (safety): Added after the plan [multi-axis, 2D] (2)

## Later: in no cut yet

Open issues that no cut has, by subject, then by priority, then the oldest first. Parked issues are not worked. An issue gets a cut when the plan of the next cut is written.

- Path kernel and 2D milling (44, and 33 parked)
- Safe G-code for the common controls (86, and 25 parked)
- Simulation and verify that tell the truth (51, and 18 parked)
- Finish a job in the app: import, setup, workspace (63, and 33 parked)
- 3D pocket and finish (14, and 7 parked)
- Turning and mill-turn (4, and 6 parked)
- Sheet cutting, nesting and EDM (12)
- Multi-axis and rotary (16, and 10 parked)
- More machines and posts (26)
- MCP, scripting and AI (4, and 4 parked)
- Release, CI and process (19, and 11 parked)
- No subject yet (20, and 2 parked)

## When a cut is done

- Each issue with the label of the cut is closed, moved to a later cut, or stands under Known issues.
- No open P1 is in the cut without a line under Known issues.
- The release gate is green on the head of the release branch.
- The release pull request has a clean counted review.
- A person or the maintainer session opened the built web app in a real browser.
