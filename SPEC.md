# TM-LMS Specification

See README.md for the authoritative locked decisions and stack.

This file can be expanded with schema sketches and endpoint outlines as implementation proceeds.

## High-level completion flow

1. Worker enters StaffID → validate against MSSQL/SWP.
2. Show previous completions + available modules (filter by work area).
3. Start module → track progress against StaffID (lightweight resume).
4. Play video with timestamped quiz gates. Hard seek block (admin exempt).
5. Fail gate → restart segment + one retry. Show tick/cross per segment at end.
6. End: draw signature + confirmation checkbox.
7. Generate PDF from template → upload to FileHold → update SWP completion → record locally.
8. Any external failure → exceptions list for admin.
