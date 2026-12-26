# Stage 1 source and test audit

Base 132adff1e19a1336d6bdeb918b28ed38ab8dfc86. Full review of 1379 lines across src/error.rs, src/grammar.rs, src/main.rs, src/output.rs, src/repository.rs, tests/preview_cli.rs.

Eight findings for independent Stage 2 review. No deletions proposed for automatic application. All 18 tests passed in ten runs. See baseline.json for wall times.

- No wholly infallible tests
- No comments that merely repeat code
- No fixed sleeps or victim sleeps

1. **Distinct paths collide in JSON** (bug)

   `src/repository.rs:131-133,160-173`

   On Unix, stage the two names with hex bytes ff and 22 5c 33 37 37 22. The default CLI returns TrackedFileCount 2 and two equal TrackedFiles strings. The literal UTF-8 name matches the quoted octal representation of the other name. Reproduced with a temporary Git index. A lossless solution needs an explicit encoding discriminator or raw byte field.

2. **The width check accepts missing output** (weak assertion)

   `src/output.rs:214-219`

   windows(2).all returns true for zero or one line. The test can catch unequal widths, so keep it. Check for both body lines before comparing widths. The integration test also exercises real table content.

3. **Generic text fallback has no CLI caller** (dead path)

   `src/main.rs:244-247 and src/output.rs:26-33,57-94,198-211`

   The only text response always supplies Some(render_text(...)). Only a unit test directly exercises the generic formatter and its line helper. Its assertions are meaningful for that helper. Verify reachability again before considering removal.

4. **Recursive tables exceed the report schema** (dead path)

   `src/main.rs:71-81 and src/output.rs:160-189`

   The sole report is an object of scalars and an optional string array. Every field enters the flat row loop. Nested objects, non-scalar arrays and a scalar root cannot occur through this CLI.

5. **Single-use serialization adapter** (wrapper)

   `src/main.rs:215-217,255`

   to_value wraps serde_json::to_value and translates the error at one call site. Inlining must retain the Other error mapping and exit 255.

6. **Full previews split the tracked list twice** (duplicate work)

   `src/repository.rs:117-118`

   The collected Vec already has the number of nonempty NUL records. Only summary mode needs a separate count without collecting. Compare counts for both modes on the conflict fixture.

7. **Two fixtures repeat the same Git commit command** (duplication)

   `tests/preview_cli.rs:221-232,398-409`

   The gitlink and partial clone fixtures repeat the local identity options, quiet commit and message. A TempDir helper could share setup while preserving both independent assertions.

8. **The table title converter has one fixed input** (constant input)

   `src/grammar.rs:7-18,112-115 and src/main.rs:271`

   The only production call converts preview-repository to PreviewRepository even for text and JSON. A literal at the table boundary would preserve the title. Check title spelling directly if simplifying.
