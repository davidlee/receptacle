# ADJ-TESTS: adjudication of the test findings (v0.6.4)

Result: 12 surviving findings, all minor. Every wrong change that the reports say survives does survive.
The five "major" ratings do not hold: in each case the code is correct today.

How this was checked. Each wrong change was applied alone to a copy of the snapshot and run against the
full suite with default features (904 tests) and with `fault-injection` (967 tests). I also ran mutation
testing over the whole crate, with every failing test recorded for each mutant: 1135 mutants, 34 missed,
913 caught, 180 that do not build, 8 timeouts. In this report a "fault" is one of those mutants or one of my 83
hand-made breaks. "Verified by execution" means the wrong change passed the whole suite.

Two patches hold the exact edits, both against the snapshot, in
`/home/david/.claude/jobs/294ecbf4/tmp/scratch/ADJ-TESTS/`: `tests-to-add.patch` and `deletions.patch`.
Applied together they pass (740 default, 799 fault-injection) and clippy is clean.

## 1. Surviving findings

### ADJ-TESTS-1 [minor] Recovery should be tested to be durable before it drops its replay material; removing its directory fsyncs passes
- Where: src/store/journal.rs:615-647 (`replay_commit`); the forward path has this test at :1298
- Evidence: both `sync_directory` calls removed from `replay_commit`: 904/0 and 967/0. `publish` replaced by a write in place: also 904/0 and 967/0.
- Consequence: a later edit could lose a committed batch if power fails just after a recovery. Nothing would report it.
- Repair: test 1 in section 4, the twin of `the_commit_orders_the_barrier_the_apply_and_the_clear_steps`.
- Status: verified by execution
- Sources: TEST-SW-1. Was major. Lowered because the code is correct, the loss needs a second failure right after a crash, and the per-file fsync is shared with the commit path, where it is pinned. It stays first because the failure would be silent. Limit: the call log records the wrapper, not the system call. Removing `sync_all()` itself passes 967/967, and no unit test can see that.

### ADJ-TESTS-2 [minor] The tests should check the names a manifest removes, not only those it writes
- Where: src/store/journal.rs:151 (`validate`), tests :963-985 and :1725
- Evidence: with the check limited to `puts`, both configurations pass. With that build, a `journal.commit` manifest holding `"removes":["../victim.txt"]` made `receptacle get a` delete the file outside the store and exit 0. The shipped build refuses it with exit 1 and deletes nothing.
- Consequence: the guard against deleting files outside the store can disappear unnoticed.
- Repair: run the existing name list through both arrays (test 2).
- Status: verified by execution
- Sources: TEST-SW-2. Was major. Lowered because the code is correct and the harm needs a damaged or crafted manifest.

### ADJ-TESTS-3 [minor] That the lock is exclusive and covers recovery and commit should be tested without a race
- Where: src/store/mod.rs:297-309, :1061, :1396; tests/append.rs:194; tests/concurrency.rs:259, :268
- Evidence: a shared lock, or releasing before the commit, fails only `simultaneous_appends_all_land` and `two_simultaneous_first_declarations`. Recovering before locking failed two tests in one run and one in the other. With no lock at all, `termination_before_the_first_lock_acquisition_leaves_nothing_half_written` still passes: the child is killed before it does anything.
- Consequence: a lock regression is caught by chance, and one named test proves nothing.
- Repair: test 3. Delete the termination test.
- Status: verified by execution
- Sources: TEST-SW-3, TEST-SW-4

### ADJ-TESTS-4 [minor] The hand-written JSON visitor should be tested on negative and very large integers
- Where: src/input.rs:111-117; test :215
- Evidence: reading every negative integer as `null` passes 904/0 (whole-crate mutation testing also found it). Casting `u64` to `i64` passes both configurations; that build stores 18446744073709551615 as -1.
- Consequence: silent corruption of stored numbers would pass. No test sends a negative integer through the parser and checks the value.
- Repair: two assertions in `one_json_value_parses_with_its_types_intact` (test 4).
- Status: verified by execution
- Sources: TEST-SW-7, widened

### ADJ-TESTS-5 [minor] Number comparison and sorting should be tested for the right answer, not only for consistency
- Where: src/numeric.rs:64-89, :116, properties :277-318; src/order.rs:110, :132, :134
- Evidence: all of these pass the suite: two fractions compare equal (0.25 and 0.75); 0.25 sorts below the integer 0; the subnormal exponent changes sign; sorting goes through `f64`; the first key's direction applies to every key; and two entities that both hold `null` in the sort field panic. The existing properties check that the order is total and transitive, which a wrong order can also be.
- Consequence: a wrong `order` or a wrong bound (`$gt` and the like) passes.
- Repair: tests 5 and 6.
- Status: verified by execution
- Sources: TEST-Q-1, TEST-Q-2, TEST-Q-3; three of the wrong changes are new. All were major. Lowered because the code is correct and a wrong order loses nothing.

### ADJ-TESTS-6 [minor] Four query rules should each have a test that fails when the rule breaks
- Where: src/select.rs:234-236; src/predicate.rs:1391-1416; src/dsl.rs:321; src/render_markdown.rs:270-278
- Evidence: each passes both configurations: sorting before `keep` filters (a dropped entity's array then refuses the query); refusing the satisfiable pair `$exists:true` with `$refers` or `$contains`; stepping one byte instead of one character in a short-form token; printing only the first truncation reason.
- Consequence: a valid query is refused, a non-ASCII token panics, or a reason goes missing.
- Repair: test 7. For the predicate, widening the random generator is not enough: I tried it and 256 cases still missed the fault. An exhaustive loop over pairs of operators catches it.
- Status: verified by execution
- Sources: TEST-Q-5, TEST-Q-6, TEST-Q-7, TEST-Q-8

### ADJ-TESTS-7 [minor] Conventions sets outside the shipped one should be tested end to end
- Where: src/conventions.rs `id_of`, :248, :336, :2558; src/main.rs `roots`; tests/conventions.rs:1198
- Evidence: each passes both configurations: giving every set the id `conventions-hygiene`; ignoring `$HOME` when `XDG_CONFIG_HOME` is unset; accepting a directory named `x.md`; accepting a frontmatter key with a space; reading a CRLF fence as frontmatter.
- Consequence: a user's own set could overwrite the shipped set's entity, or not be found under the default configuration directory.
- Repair: test 8.
- Status: verified by execution
- Sources: TEST-SH-1, TEST-SH-2, TEST-SH-5, TEST-SH-6. The first two were major. Lowered because the code is correct.

### ADJ-TESTS-8 [minor] Tests of the guide should notice a missing section and leave its wording free; they do the reverse
- Where: src/learn.rs:725-1885; tests/cli_contract.rs:434; release-number checks at src/spec.rs:448 and :759, src/cli.rs:1398, tests/compatibility.rs:275, tests/cli_contract.rs:548, :713, :809, :860, :884
- Evidence: five of the 19 sections (Appending, Replacing, Batch responses, Reading only what you need, Opaque ids) can be cut to "gone." with no failure. Meanwhile src/learn.rs changed in 36 commits, and nearly every feature commit re-cut its pins. cli_contract.rs:434 requires the text "0.2", which keeps the stale phrase "cannot be filtered at all in 0.2" in the guide.
- Consequence: edits to prose cost test edits, while lost content passes.
- Repair: test 9, then the deletions and the rewrite in section 3. Drop the "0.2" pin and the checks that a message lacks "0.1" or "0.2".
- Status: verified by execution
- Sources: TEST-SH-3 (was major), TEST-SH-9. Lowered because no behaviour is at risk.

### ADJ-TESTS-9 [minor] The README's jq exporter should be checked; its test skips when the program is broken
- Where: tests/readme_example.rs `readme_exporter`; docs/cli.md (the `jq` block)
- Evidence: a syntax error in the documented program, and relabelling its fence, each pass both configurations. The helper returns `None` for every failure, and `None` means "jq is not installed".
- Consequence: users copy a program that does not run.
- Repair: skip only when starting jq fails with `NotFound` (test 10).
- Status: verified by execution
- Sources: TEST-SH-4

### ADJ-TESTS-10 [minor] Crash tests named "applied" should stop after the step; they stop inside its first write
- Where: tests/durability_crash.rs:621, :631, :1100-1123, :1439; src/store/journal.rs:442-448
- Evidence: `publish` passes one boundary to the write, the fsync and the rename, and the abort takes the first arrival. The assertion in `recovery_put_replayed` is `ALPHA_FILE.is_file()`, which the starting store already satisfies. The coverage guard searches the source for function names.
- Consequence: the suite claims crash points that it never reaches. The risk is limited, because replay repeats every step.
- Repair: arrive at the applied boundaries only after the rename, and assert the published bytes. See REWRITE in section 3.
- Status: verified by reading
- Sources: TEST-SW-5

### ADJ-TESTS-11 [minor] Some tests cannot fail for the reason they state
- Where: src/spec.rs:518; tests/dsl.rs:808-822, :829; src/select.rs:622; tests/traversal.rs:1168-1176; tests/render.rs:386-391; src/store/fs.rs:397
- Evidence: accepting an extra key `reverse` passes `the_ten_keys_are_accepted_and_nothing_else_is`. Reversing the short form's field order passes the test that says it pins that order. `sync_file_and_sync_directory_are_the_fsync_sites` passes with the fsync removed. tests/dsl.rs:829 checks the comments of its own file.
- Consequence: the names and comments claim guards that do not exist.
- Repair: sections 3 DELETE and REWRITE.
- Status: verified by execution (spec, dsl order, fs); the rest by reading
- Sources: TEST-Q-9, TEST-Q-10 (was nit), TEST-SW-10

### ADJ-TESTS-12 [minor] One fact should be tested at one level; most are tested at two or three
- Where: section 3 lists 181 tests
- Evidence: the median mutant fails 15 tests. Of 913 caught mutants, 43 are caught by one test only, and only 29 tests are ever the only one. Deleting 181 tests adds no surviving mutant.
- Consequence: a change of behaviour or wording has to be made in several tests. This is the largest avoidable cost in the suite.
- Repair: the deletion list.
- Status: verified by execution
- Sources: TEST-SW-9, TEST-Q-11, TEST-SH-7, TEST-SH-8, TEST-SH-10

## 2. Rejected, downgraded, and the 17 missed mutants

Lowered from major to minor, for the reasons given above: TEST-SW-1, TEST-SW-2, TEST-Q-1, TEST-Q-2, TEST-Q-3, TEST-SH-1, TEST-SH-2, TEST-SH-3.

Lowered to nit and not carried as findings:
- **TEST-SW-6** (recovery's refusals of non-regular entries). A journal state that is a file is refused with or without the check; only the message changes. For a staged directory, the build without the check did publish the first file, as the report inferred, but it then refused and kept the journal. That batch was already committed, so nothing wrong was published. Moving the temporary cleanup first removes only `.tmp` copies whose originals are staged. One assertion for that last case is in the patch because it is free.
- **TEST-SW-8** (a generated id equal to a nested explicit id). The wrong change survives, but the chance of a collision is about 1 in 2.5 x 10^14 per draw. The patch extends an existing test by one case.

Rejected in part:
- **TEST-SW-9**, "point the fs tests at the live path". ADJ-STRUCTURE deletes `publish_file`; its tests go with it. The live path is pinned by `the_commit_orders_the_barrier_the_apply_and_the_clear_steps`.
- **TEST-SH-7**, "19 inline conventions tests repeat the integration tests". Confirmed and extended to 21, but `a_layer_that_cannot_be_opened_is_an_error` and `the_four_derived_keys_are_refused_by_name` stay.
- **TEST-Q-4** (hostile ids in the notice). The behaviour belongs to the other adjudicator. The missing test is real; it must arrive with the fix, because it fails today.

The 17 missed mutants in the store:

| Mutant | Class | Reason |
|---|---|---|
| mod.rs:327 `AlreadyExists` guard always true | harmless | another `mkdir` error is reported by the next step instead |
| mod.rs:363 `StoreLock::drop` does nothing | equivalent | closing the file releases the lock |
| mod.rs:437 `NotFound` guard always true | real gap, nit | an I/O error would read as "absent"; hard to provoke portably, so no test proposed |
| fault.rs:70, :71 `aborting_at` | harmless | test harness only |
| index.rs:81 `Index::empty` | equivalent | same value |
| index.rs:203 `is_empty` | harmless | only tests call it |
| journal.rs:308 `NotFound` guard always true | harmless | an unreadable directory fails at the next write |
| journal.rs:388, :424 `==` to `!=` | harmless | swaps two boundary labels, used only in messages and fault names |
| journal.rs:481, :485 (three) | harmless | best-effort cleanup; its error is discarded in favour of the original |
| journal.rs:497 `NotFound` guard always true | real gap, nit | a failed unlink check would count as removed; the same portability limit |
| journal.rs:718 (two) | harmless | text of a diagnostic |

The harmless rows for :308, :327 and the two real gaps are judged by reading. Outside those files, 17 more mutants were missed. Real gaps: input.rs:112, numeric.rs:68 and :116, order.rs:132, conventions.rs:336 (all covered by section 4), and cli.rs:339, a nit (`get --field` with no store would name the entity instead of the missing store). The other 11 are equivalent or cosmetic.

## 3. Deletion list and result

### Result of applying it

| Check | Before | After |
|---|---|---|
| Tests, default / fault-injection | 904 / 967 | 727 / 786, all pass |
| clippy `--all-targets`, both configurations; `cargo fmt --check` | clean | clean |
| Lines in `src` and `tests` | 40,128 | 35,809 (4,319 fewer, 64 of them production) |
| Production lines covered | 4,208 of 4,327 (97.2%) | 4,186 of 4,306 (97.2%) |
| Mutation run, prescribed options | 17 missed of 376 viable | the same 17 missed of 375 viable |

- **Production lines removed (64).** `fs::publish_file`, `boundary::Track` and `track()`, whose only callers were deleted tests. ADJ-STRUCTURE deletes them too. This accounts for 21 of the 22 covered lines that are gone and for the one viable mutant fewer.
- **The other lost line** is the `continue` for a repeated label at src/walk.rs:283. No request reaches it: `Fields::parse` already drops repeats. Delete that guard as well.
- **Returned to the suite.** `a_store_that_is_not_there_is_refused_rather_than_read_as_empty` and `every_store_refusal_is_exit_one`: without them three production statements were no longer run. The mutation run was made before these two came back, so it is the stricter case.
- **Whole crate.** By the recorded failures, every other caught mutant still has a remaining test that fails for it.

### DELETE (181 tests)

"n faults" is the number of faults that failed the deleted test. Every one of them also failed at least one kept test. The tests after the arrow together catch the listed faults; "and others" means more than three were needed. Some catchers are broad end-to-end tests. File names without a folder are in `tests/`, or in `src/` for an inline test.
180 tests 3905 lines; 1 orphans of 1135
('src/store/fs.rs:115:5: replace publish_file -> Result<(), StoreError> with Ok(())', ['store::fs::tests::publish_file_fsyncs_the_temporary_before_the_rename_and_the_directory_after_it', 'store::fs::tests::the_protocol_temporary_is_the_one_publish_uses'])
ORPHAN src/store/fs.rs:115:5: replace publish_file -> Result<(), StoreError> with Ok(()) ['store::fs::tests::publish_file_fsyncs_the_temporary_before_the_rename_and_the_directory_after_it', 'store::fs::tests::the_protocol_temporary_is_the_one_publish_uses']
SURVIVES BREAK fs_write_no_loop_sync
SURVIVES BREAK or_null
SURVIVES BREAK getfield_creates

**src/cli.rs** (12 tests, 130 lines)

- `version_is_answered_as_the_crate_version` :1147 (2 faults) -> `help_and_version_exit_zero_and_touch_no_store` (cli_contract.rs)
- `learn_is_answered_without_a_store` :1159 -> break "guide prints empty" fails cli_contract `learn_prints_the_guide_on_stdout_and_touches_no_store`
- `no_subcommand_is_rejected_as_missing` :1167 -> main.rs `no_command_is_rejected_with_exit_two_and_nothing_on_stdout`
- `an_unknown_subcommand_is_rejected_by_name` :1172 (6 faults) -> `claps_own_refusals_are_unchanged_and_named` (cli_contract.rs)
- `a_duplicate_key_is_refused_while_the_operand_is_parsed` :1061 (6 faults) -> `depth_without_a_direction_is_refused_while_the_specification_accepts_it` (cli_contract.rs)
- `trailing_input_is_refused_while_the_operand_is_parsed` :1074 (5 faults) -> `depth_without_a_direction_is_refused_while_the_specification_accepts_it` (cli_contract.rs)
- `a_double_dash_reaches_an_opaque_id` :1213 (3 faults) -> `a_double_dash_reaches_an_opaque_id_that_begins_with_a_hyphen` (cli_contract.rs)
- `heading_level_accepts_one_to_six` :1353 (8 faults) -> `heading_level_outside_one_to_six_exits_two_with_our_own_diagnostic` (cli_contract.rs)
- `heading_level_outside_one_to_six_is_our_rejection_not_clap_and_not_a_range_error` :1363 (4 faults) -> `heading_level_outside_one_to_six_exits_two_with_our_own_diagnostic` (cli_contract.rs)
- `mermaid_is_refused_with_the_release_that_plans_it` :1385 (2 faults) -> `mermaid_is_refused_with_exit_two_naming_the_release_that_plans_it` (cli_contract.rs)
- `claps_own_usage_code_is_the_briefs_two` :1434 -> asserts clap's own constant; cannot fail through this crate
- `the_conventions_help_does_not_claim_the_set_is_embedded` :1121 (2 faults) -> `a_missing_operand_on_a_terminal_prints_the_usage_after_the_diagnostic` (main.rs)

**src/main.rs** (4 tests, 66 lines)

- `help_prints_the_grammar_on_stdout_and_succeeds` :384 (4 faults) -> `q_takes_its_bare_positional_so_the_usage_line_says_tokens` (cli_contract.rs)
- `version_prints_the_crate_version_on_stdout_and_succeeds` :418 (4 faults) -> `help_and_version_exit_zero_and_touch_no_store` (cli_contract.rs)
- `learn_prints_the_embedded_guide_ending_in_exactly_one_newline` :430 (4 faults) -> `learn_prints_the_guide_on_stdout_and_touches_no_store` (cli_contract.rs)
- `an_unknown_command_is_rejected_by_name_with_exit_two_and_nothing_on_stdout` :450 (12 faults) -> `an_unknown_subcommand_exits_two_with_nothing_on_stdout` (cli_contract.rs)

**src/conventions.rs** (21 tests, 708 lines)

- `the_listing_holds_one_line_per_shipped_set` :914 (27 faults) -> `the_listing_reports_a_broken_file_and_succeeds` (conventions.rs), `the_listing_is_layer_major_then_by_name` (conventions.rs)
- `a_named_set_resolves_to_its_prose_and_an_unnamed_one_to_the_listing` :935 (19 faults) -> `the_prose_says_the_seeded_body_is_advice_and_points_at_the_guide` (conventions.rs)
- `a_broken_winner_refuses_at_exit_one_naming_its_path` :1019 (38 faults) -> `a_broken_project_set_shadows_a_good_user_set` (conventions.rs), `the_listing_reports_a_broken_file_and_succeeds` (conventions.rs)
- `json_without_a_name_is_a_usage_error_naming_the_flag` :1068 (3 faults) -> `json_without_a_name_is_still_a_usage_error` (conventions.rs)
- `any_other_format_is_refused_before_the_name_is_read` :1078 (1 fault) -> `an_unknown_format_is_still_refused_before_the_operand` (conventions.rs)
- `the_seed_is_the_body_under_a_fixed_id_and_the_crates_version` :1089 (16 faults) -> `the_seed_key_set_is_six_names` (conventions.rs), `the_seed_names_its_source_and_the_authors_version` (conventions.rs)
- `the_seed_is_one_compact_line_ending_in_one_newline` :1121 (21 faults) -> `compact_omits_the_previous_body_the_re_install_replaced` (conventions.rs)
- `the_source_is_the_conventions_leaf_path` :1143 (6 faults) -> `the_seed_names_its_source_and_the_authors_version` (conventions.rs)
- `a_file_sets_version_is_the_authors` :1179 (12 faults) -> `the_seed_names_its_source_and_the_authors_version` (conventions.rs)
- `a_git_file_marks_a_repository` :1412 (3 faults) -> `a_worktree_is_a_repository` (conventions.rs)
- `the_project_layer_beats_the_user_layer` :2267 (22 faults) -> `the_project_set_beats_the_user_set_beats_the_binary` (conventions.rs)
- `an_absent_layer_is_not_an_error` :2350 (13 faults) -> `the_listing_reports_a_broken_file_and_succeeds` (conventions.rs)
- `an_unreadable_layer_is_an_error` :2377 (9 faults) -> `an_unreadable_layer_exits_one` (conventions.rs)
- `a_set_that_only_the_user_layer_holds` :2713 (17 faults) -> `the_source_is_the_same_at_every_layer` (conventions.rs)
- `the_binary_layer_carries_the_crates_version` :2667 (25 faults) -> `the_project_set_beats_the_user_set_beats_the_binary` (conventions.rs), `the_seed_names_its_source_and_the_authors_version` (conventions.rs), `the_shipped_set_is_the_same_reader_as_a_file` (conventions.rs)
- `a_set_that_declares_no_summary_lists_with_a_dash` :1980 (5 faults) -> `the_bare_command_lists_exactly_one_set_on_one_line` (conventions.rs), `a_worktree_is_a_repository` (conventions.rs)
- `an_in_force_set_without_a_summary_lists_with_a_dash` :2005 (7 faults) -> `the_listing_is_layer_major_then_by_name` (conventions.rs)
- `the_path_column_is_absolute_for_a_file_and_a_leaf_for_the_binary` :2201 (24 faults) -> `the_project_set_beats_the_user_set_beats_the_binary` (conventions.rs), `a_worktree_is_a_repository` (conventions.rs)
- `the_binary_row_is_shadowed_by_a_nearer_file` :2111 (17 faults) -> `the_project_set_beats_the_user_set_beats_the_binary` (conventions.rs)
- `a_broken_set_still_wins_its_name` :3087 (23 faults) -> `a_broken_project_set_shadows_a_good_user_set` (conventions.rs), `the_four_derived_keys_are_refused_by_name` (conventions.rs)
- `the_four_derived_keys_exit_one` :1948 (17 faults) -> `the_four_derived_keys_are_refused_by_name` (conventions.rs), `a_broken_project_set_shadows_a_good_user_set` (conventions.rs)

**src/learn.rs** (18 tests, 296 lines)

Apply test 9 first: without these tests the References section also becomes deletable. The words they look for can stand anywhere in the guide. When the section they describe is gutted, a kept test fails, except for References. `the_guide_states_that_identity_predicates_and_projections_use_rec_id` mostly asserts on the example constants, which `the_guide_prints_the_examples_the_fixture_executes` holds byte for byte.

- `the_guide_covers_the_0_1_surface` :725
- `the_guide_teaches_the_0_2_keys_and_the_release_notice_is_gone` :789
- `a_dollar_prefixed_field_name_cannot_be_filtered_in_0_2` :929
- `the_guide_names_traversal_labels_as_top_level_fields_in_both_directions` :937
- `the_guide_describes_the_traversal_member_and_both_truncation_reasons` :1056
- `the_guide_states_the_recipe_with_its_direction` :1145
- `the_guide_states_the_completeness_guard_clause_by_clause` :1208
- `the_guide_states_that_the_guard_is_client_side` :1221
- `the_guide_states_what_budget_does_not_bound` :1234
- `the_guide_ends_with_exactly_one_newline` :1265 (1 fault) -> `the_sections_are_the_guide_after_its_introduction` (learn.rs)
- `the_guide_calls_query_the_complete_surface` :1683
- `the_guide_teaches_that_rec_id_is_the_identity_key` :1748
- `the_guide_teaches_that_an_ordinary_id_is_data` :1763
- `the_guide_warns_that_a_payload_field_named_rec_id_is_interpreted_structurally` :1772
- `the_guide_states_that_identity_predicates_and_projections_use_rec_id` :1783
- `the_guide_states_that_older_stores_are_refused_and_never_migrated` :1832
- `the_guide_states_that_a_query_on_the_old_spelling_returns_nothing` :1852
- `the_guide_states_that_a_field_no_entity_carries_fails_every_operator` :1872

**src/store/mod.rs** (26 tests, 357 lines)

- `the_registry_is_not_empty_and_both_tracks_are_represented` :604 (1 fault) -> `recovery_interrupted__recovery_temporaries_removed` (durability_crash.rs)
- `the_registry_lists_each_boundary_once` :614 -> break "duplicate entry" fails `every_boundary_name_is_unique_and_round_trips`
- `every_name_is_lowercase_snake_case` :634 (1 fault) -> `every_boundary_name_is_unique_and_round_trips` (mod.rs)
- `the_two_groups_agree_with_the_track_each_boundary_reports` :649 -> sole caller of `Track`/`track()`; delete them with it (ADJ-1)
- `the_barrier_apply_and_recovery_boundaries_are_registered_by_name` :660 (5 faults) -> `recovery_interrupted__recovery_temporaries_removed` (durability_crash.rs), `interrupted_at__parent_directory_synced` (durability_crash.rs)
- `an_unregistered_name_is_not_a_boundary` :688 (2 faults) -> `aborting_at_a_named_boundary_ends_the_process` (fault.rs)
- `a_parsed_entity_with_a_valid_identity_is_accepted` :727 (1 fault) -> `a_valid_nested_identity_loads` (store_corruption.rs)
- `nested_identities_inside_objects_and_arrays_are_accepted` :738 (2 faults) -> `the_items_of_an_array_are_values_and_what_they_nest_is_not` (census.rs)
- `scalars_below_the_root_are_ignored` :768 (2 faults) -> `the_items_of_an_array_are_values_and_what_they_nest_is_not` (census.rs)
- `a_malformed_identity_below_the_root_names_its_path_and_the_rule` :781 (12 faults) -> `get_refuses_malformed_stored_identity_with_its_path` (cli_contract.rs)
- `an_identity_inside_an_array_reports_its_position` :796 (15 faults) -> `the_earliest_array_position_reports_the_identity` (store_corruption.rs)
- `the_root_object_is_walked_too` :804 (10 faults) -> `an_identity_path_escapes_object_keys_and_numbers_array_positions` (store_corruption.rs)
- `a_valid_reference_shaped_object_does_not_stop_the_walk` :817 (13 faults) -> `a_valid_reference_shaped_object_does_not_stop_the_walk` (store_corruption.rs)
- `identity_paths_escape_object_keys_and_number_array_positions` :830 (14 faults) -> `an_identity_path_escapes_object_keys_and_numbers_array_positions` (store_corruption.rs)
- `the_lexically_first_object_key_reports_the_identity` :843 (13 faults) -> `the_lexically_first_object_key_reports_the_identity` (store_corruption.rs)
- `the_earliest_array_position_reports_the_identity` :853 (17 faults) -> `the_earliest_array_position_reports_the_identity` (store_corruption.rs)
- `a_deep_chain_reports_the_whole_traversal_path` :861 (13 faults) -> `the_earliest_array_position_reports_the_identity` (store_corruption.rs)
- `a_large_nested_array_of_identity_bearing_objects_is_accepted` :923 (1 fault) -> `the_earliest_array_position_reports_the_identity` (store_corruption.rs)
- `the_loader_returns_every_entity_the_index_explains` :1103 (44 faults) -> `select_returns_identity_alone_or_identity_beside_the_ordinary_id` (cli_contract.rs), `every_commit_stages_a_fresh_index_even_when_no_mapping_changes` (journal.rs)
- `an_entry_the_index_does_not_explain_is_refused_naming_it` :1140 (28 faults) -> `an_unexplained_entry_is_refused_naming_it` (store_corruption.rs), `a_mapped_file_that_is_not_there_is_refused_naming_it` (index.rs)
- `the_journal_states_and_the_temporary_namespace_are_explained` :1176 (49 faults) -> `the_stores_own_names_and_journal_states_are_explained` (store_corruption.rs), `a_top_level_manifest_is_not_an_explained_entry` (mod.rs)
- `an_index_less_store_holding_entity_files_is_refused_not_read_as_empty` :1188 (15 faults) -> `an_index_less_store_that_holds_entity_files_is_refused_not_initialised_over` (store_corruption.rs)
- `an_id_that_disagrees_with_its_index_key_names_the_file_and_both_ids` :1219 (41 faults) -> `an_id_that_disagrees_with_its_index_key_is_refused_naming_the_file` (store_corruption.rs), `interrupted_at__staged_index_written` (durability_crash.rs)
- `an_entity_file_that_is_not_an_object_is_refused` :1250 (37 faults) -> `a_non_object_entity_file_is_still_refused_as_not_an_object` (store_corruption.rs), `a_malformed_entity_file_is_refused_rather_than_repaired` (mod.rs)
- `a_symlinked_entity_file_is_refused_rather_than_followed` :1264 (37 faults) -> `a_symlinked_entity_file_is_refused_rather_than_followed` (store_corruption.rs), `a_malformed_entity_file_is_refused_rather_than_repaired` (mod.rs)
- `a_symlinked_index_is_refused_rather_than_followed` :1284 (17 faults) -> `a_symlinked_entity_file_is_refused_rather_than_followed` (store_corruption.rs)

**src/store/fs.rs** (3 tests, 69 lines)

- `publish_file_fsyncs_the_temporary_before_the_rename_and_the_directory_after_it` :314 -> sole caller of `publish_file`; delete it with it (ADJ-1)
- `the_protocol_temporary_is_the_one_publish_uses` :373 -> same
- `sync_file_and_sync_directory_are_the_fsync_sites` :397 -> cannot fail for its claim: with `sync_all()` removed from the fsync helper it still passes (967/967)

**src/store/journal.rs** (6 tests, 114 lines)

- `a_manifest_that_writes_nothing_round_trips` :910 (6 faults) -> `the_barrier_stages_every_put_and_the_manifest_before_the_decision` (durability_crash.rs)
- `the_index_is_a_legal_put_because_every_commit_stages_one` :1004 -> break "index.json refused as a put" fails 24 tests in durability_crash and concurrency
- `a_commit_publishes_every_put_and_removal_and_leaves_no_journal_behind` :1365 (76 faults) -> `a_failed_recovery_removal_replay_leaves_the_commit_state_for_the_next_command` (durability_crash.rs), `reapplying_a_declaration_later_leaves_every_file_as_it_was` (roundtrip.rs), `the_commit_orders_the_barrier_the_apply_and_the_clear_steps` (journal.rs)
- `a_barrier_failure_before_the_decision_discards_the_staging_state` :1391 (72 faults) -> `a_failed_commit_rename_is_pre_commit_and_discards_the_staging_state` (durability_crash.rs), `interrupted_at__removals_applied` (durability_crash.rs), `a_failed_staged_put_fsync_is_pre_commit` (durability_crash.rs)
- `a_failure_after_the_decision_leaves_the_commit_state_behind` :1425 (64 faults) -> `a_failed_recovery_done_rename_leaves_the_commit_state_for_the_next_command` (durability_crash.rs), `a_failed_parent_fsync_after_the_decision_rolls_forward` (durability_crash.rs)
- `recovery_replays_a_commit_state_totally_and_clears_it` :1628 (99 faults) -> `a_failed_recovery_done_rename_leaves_the_commit_state_for_the_next_command` (durability_crash.rs), `recovery_refuses_a_commit_state_that_disagrees_with_its_staging_directory` (journal.rs)

**src/entity.rs** (8 tests, 86 lines)

- `the_root_ordering_holds_in_the_pretty_form_too` :455 (4 faults) -> `the_file_form_is_pretty_and_puts_the_entity_id_first` (entity.rs)
- `canonical_bytes_name_rec_id_first_wherever_an_entity_node_appears` :547 (4 faults) -> `an_entity_node_names_its_id_first_wherever_it_appears` (entity.rs)
- `an_id_only_object_is_a_reference` :636 (5 faults) -> `scan_refs_carries_the_label_through_arrays_and_embedded_objects` (entity.rs), `a_reference_already_there_changes_nothing` (append.rs)
- `an_id_plus_fields_is_an_entity_node_too` :644 (6 faults) -> `reference_recognition_reads_only_the_structural_key` (entity.rs)
- `an_object_without_an_id_is_not_an_entity_node` :652 (3 faults) -> `reference_recognition_reads_only_the_structural_key` (entity.rs)
- `a_scalar_is_not_an_entity_node` :660 (3 faults) -> `reference_recognition_reads_only_the_structural_key` (entity.rs)
- `a_value_without_an_id_is_rendered_lexically` :495 (2 faults) -> `only_a_nonempty_string_without_whitespace_is_a_value` (census.rs)
- `a_malformed_id_is_rejected_rather_than_treated_as_absent` :668 (7 faults) -> `an_invalid_id_is_rejected_and_never_generated` (declare.rs)

**src/declare.rs** (3 tests, 52 lines)

- `normalisation_is_deterministic_for_a_given_id_source` :1030 and :1242 (two tests of one name) (26 faults) -> `an_over_cap_graph_makes_the_naive_composition_answer_no_open_questions` (fixture.rs)
- `the_fold_is_idempotent` :1276 (6 faults) -> `the_fold_coalesces_repeated_declarations` (declare.rs), `only_line_breaks_are_trimmed_at_the_join` (append.rs)

**src/error.rs** (2 tests, 34 lines)

- `the_exit_codes_are_the_briefs` :843 (1 fault) -> `get_refuses_malformed_stored_identity_with_its_path` (cli_contract.rs)
- `the_new_refusal_joins_every_inventory` :1080 (4 faults) -> `a_broken_project_set_shadows_a_good_user_set` (conventions.rs)

**src/numeric.rs** (2 tests, 28 lines)

- `the_domain_switching_cycle_does_not_arise` :205 (23 faults) -> `a_bound_selects_like_typed_values_on_its_side_of_the_operand` (predicates.rs)
- `equal_numbers_compare_equal` :308 (2 faults) -> `the_same_value_in_either_representation_compares_equal` (numeric.rs)

**src/order.rs** (2 tests, 27 lines)

- `equal_sort_values_fall_back_to_id_ascending` :250 (9 faults) -> `missing_values_sort_last_per_key_and_never_as_a_final_partition` (order.rs), `direction_reverses_present_values_but_never_the_id_tiebreak` (order.rs)
- `an_array_in_an_order_field_is_rejected_even_with_a_single_candidate` :337 (8 faults) -> `an_unsortable_order_value_is_rejected_through_select` (select.rs)

**src/render_markdown.rs** (4 tests, 60 lines)

- `truncation_leads_the_document_without_a_row_count` :703 (42 faults) -> `the_notice_leads_the_document_above_a_body_ending_in_an_unclosed_comment` (render.rs), `truncation_and_missing_share_one_leading_block` (render.rs)
- `both_notices_are_one_leading_block_with_truncation_first` :737 (59 faults) -> `truncation_and_missing_share_one_leading_block` (render.rs), `render_pins_its_markdown_text` (compatibility.rs)
- `a_missing_notice_leads_entity_content` :755 (48 faults) -> `show_ids_renders_identity_in_addition_to_the_content` (render_markdown.rs), `a_zero_entity_selection_emits_the_missing_notice_and_no_entity_output` (render.rs), `each_entity_gets_its_own_span` (render_markdown.rs)
- `a_zero_entity_selection_emits_the_missing_notice_and_no_entity_output` :767 (25 faults) -> `a_zero_entity_selection_emits_the_missing_notice_and_no_entity_output` (render.rs)

**src/select.rs** (5 tests, 80 lines)

- `an_empty_from_selects_nothing_without_error` :523 (9 faults) -> `a_zero_entity_selection_still_carries_every_diagnostics_field` (selection.rs)
- `missing_roots_never_consume_the_limit` :557 (17 faults) -> `missing_roots_are_reported_without_consuming_the_limit` (selection.rs), `roots_order_limit_and_the_envelope_are_one_pipeline` (selection.rs), `missing_values_sort_last_per_key_and_never_as_a_final_partition` (order.rs)
- `a_selection_borrows_the_stores_ids_rather_than_copying_them` :622 (8 faults) -> `a_traversal_selection_carries_a_traversal_member_that_get_never_has` (selection.rs)
- `get_bypasses_the_default_limit_and_never_truncates` :735 (8 faults) -> `get_through_the_lib_target_never_truncates` (selection.rs)
- `the_walks_edges_follow_result_order_not_discovery_order` :773 (65 faults) -> `edges_follow_result_order_not_discovery_order` (traversal.rs), `a_cycle_over_minted_ids_is_one_declaration` (mint.rs)

**src/spec.rs** (3 tests, 42 lines)

- `query_accepts_the_0_1_keys` :299 (16 faults) -> `roots_order_limit_and_the_envelope_are_one_pipeline` (selection.rs), `limit_counts_kept_entities_in_sorted_order` (keep.rs)
- `the_traversal_keys_are_absent_and_depth_is_one_by_default` :643 (3 faults) -> `a_traversal_query_adds_one_member_beside_the_pinned_0_1_envelope` (compatibility.rs)
- `depth_without_a_traversal_key_is_accepted_and_inert` :727 (4 faults) -> `depths_and_edges_describe_the_kept_and_the_rest_describes_the_walk` (keep.rs), `where_accepted_adds_a_predicate_without_disturbing_the_pinned_query` (compatibility.rs)

**src/walk.rs** (10 tests, 204 lines)

- `named_fields_are_grouped_in_query_order_not_the_scans_lexical_order` :407 (38 faults) -> `named_fields_beat_the_lexical_scan` (traversal.rs)
- `a_cycle_terminates_with_each_entity_expanded_once` :453 (29 faults) -> `an_entity_reachable_twice_through_one_field_contributes_one_edge` (traversal.rs), `r_renders_what_render_renders` (cli_contract.rs)
- `a_self_reference_is_discovered_once_and_does_not_requeue` :477 (24 faults) -> `nested_and_embedded_references_are_discovered_exactly_as_scan_refs_reports_them` (walk.rs), `r_renders_what_render_renders` (cli_contract.rs)
- `a_repeated_dangling_triple_is_recorded_once` :518 (36 faults) -> `dangling_dedupes_by_triple_in_encounter_order` (traversal.rs)
- `the_depth_boundary_is_frontier_not_truncation` :562 (37 faults) -> `a_budget_that_leaves_only_depth_boundary_nodes_is_complete` (traversal.rs), `depth_zero_is_never_budget_truncation` (traversal.rs)
- `an_unbounded_budget_never_exhausts_the_walk_or_cuts_the_queue` :614 (35 faults) -> `a_budget_that_leaves_only_depth_boundary_nodes_is_complete` (traversal.rs)
- `a_budget_equal_to_the_expansions_completes_the_walk` :634 (36 faults) -> `a_budget_equal_to_the_permitted_expansions_completes_the_walk` (traversal.rs)
- `one_expansion_short_declines_a_permitted_expansion_and_frontiers_the_queues_rest` :653 (39 faults) -> `one_fewer_than_the_permitted_expansions_declines_the_next_permitted_one` (traversal.rs), `a_budget_equal_to_the_permitted_expansions_completes_the_walk` (traversal.rs)
- `a_traversal_that_requests_no_field_expands_nothing_and_spends_no_budget` :673 (11 faults) -> `an_exhausted_budget_is_reported_even_when_nothing_is_kept` (keep.rs), `edges_spends_no_traversal_budget` (traversal.rs)
- `a_traversal_that_requests_no_field_still_frontiers_at_a_zero_depth_boundary` :697 (9 faults) -> `follow_empty_still_honours_backlinks_and_the_depth_bound` (traversal.rs), `depth_zero_is_never_budget_truncation` (traversal.rs)

**tests/cli_contract.rs** (7 tests, 246 lines)

- `compact_omits_previous_and_changes_nothing_else` :328 (143 faults) -> `compact_omits_the_previous_body_the_re_install_replaced` (conventions.rs), `a_receipt_carries_the_full_previous_entity_under_rec_id` (cli_contract.rs)
- `follow_refuses_malformed_stored_identity_outside_the_followed_field` :997 (142 faults) -> `get_refuses_malformed_stored_identity_with_its_path` (cli_contract.rs), `a_requested_field_no_entity_carries_is_accepted` (cli_contract.rs), `a_full_selection_renders_identity_heading_body_and_fields_in_order` (render.rs) and others
- `follow_over_the_same_graph_uncorrupted_returns_both_entities` :1042 (176 faults) -> `an_over_cap_graph_makes_the_naive_composition_answer_no_open_questions` (fixture.rs), `a_traversal_response_keeps_its_container_names` (cli_contract.rs)
- `render_refuses_the_same_corrupt_store` :1078 (110 faults) -> `get_refuses_malformed_stored_identity_with_its_path` (cli_contract.rs)
- `drop_applies_to_an_ordinary_id_field` :1511 (152 faults) -> `order_by_an_ordinary_id_keeps_ordinary_field_semantics` (cli_contract.rs), `the_briefs_end_to_end_example_runs_every_step_0_2_can` (compatibility.rs)
- `the_two_call_recipe_reads_the_same_both_ways` :1666 (220 faults) -> `the_two_call_recipe_runs_in_both_spellings` (fixture.rs), `query_reads_its_specification_from_a_pipe_on_stdin_and_exits_zero` (cli_contract.rs), `open_items_under_a_container_answer_in_one_call_in_every_verb` (keep.rs)
- `an_empty_r_line_renders_the_empty_specification` :2405 (143 faults) -> `an_empty_new_text_deletes_the_old` (replace.rs), `r_renders_what_render_renders` (cli_contract.rs)

**tests/compatibility.rs** (4 tests, 84 lines)

- `query_pins_the_default_limit_of_one_hundred` :126 (139 faults) -> `query_pins_its_defaults` (compatibility.rs), `an_over_cap_graph_makes_the_naive_composition_answer_no_open_questions` (fixture.rs)
- `get_pins_explicit_order_and_missing` :179 (149 faults) -> `delete_reports_deleted_and_missing_deduped_in_first_occurrence_order` (cli_contract.rs), `every_readme_transcript_runs_and_prints_what_it_records` (readme_example.rs)
- `an_unknown_key_is_refused_without_naming_0_2` :265 (115 faults) -> `depth_without_a_direction_is_refused_while_the_specification_accepts_it` (cli_contract.rs), `a_declaration_with_nothing_to_write_succeeds_without_creating_a_store` (cli_contract.rs)
- `learn_writes_a_non_empty_guide_and_touches_no_store` :380 (5 faults) -> `learn_prints_the_guide_on_stdout_and_touches_no_store` (cli_contract.rs)

**tests/concurrency.rs** (1 tests, 71 lines)

- `termination_before_the_first_lock_acquisition_leaves_nothing_half_written` :268 (122 faults) -> `a_first_write_reads_the_clock_once` (main.rs), `a_bad_cutoff_is_refused_before_the_store` (cli_contract.rs), `a_reference_already_there_changes_nothing` (append.rs)

**tests/conventions.rs** (5 tests, 146 lines)

- `the_seed_title_is_the_heading_verbatim` :306 (27 faults) -> `a_named_set_prints_the_body_verbatim` (conventions.rs)
- `the_deferred_epistemic_records_set_is_refused_rather_than_half_shipped` :358 (30 faults) -> `an_unknown_name_still_exits_two` (conventions.rs)
- `the_seed_is_one_compact_line` :506 (38 faults) -> `compact_omits_the_previous_body_the_re_install_replaced` (conventions.rs), `the_seed_names_its_source_and_the_authors_version` (conventions.rs), `the_stdout_form_is_compact_and_puts_the_entity_id_first` (entity.rs) and others
- `the_prose_and_the_seed_agree_on_the_body` :1076 (29 faults) -> `the_seed_names_its_source_and_the_authors_version` (conventions.rs)
- `a_bare_markdown_file_lists_with_a_dash` :1539 (42 faults) -> `no_repository_means_the_cwd_and_no_walk_up` (conventions.rs)

**tests/dsl.rs** (3 tests, 72 lines)

- `each_refusal_test_names_the_change_that_reddens_it` :829 -> asserts on the comments of its own file
- `a_json_operand_is_refused_by_name` :423 (2 faults) -> `depth_without_a_direction_is_refused_while_the_specification_accepts_it` (cli_contract.rs)
- `a_brace_led_id_is_refused_by_the_same_sentence_as_a_json_word` :436 (2 faults) -> `depth_without_a_direction_is_refused_while_the_specification_accepts_it` (cli_contract.rs)

**tests/durability_crash.rs** (2 tests, 30 lines)

- `an_armed_failure_is_cleared_when_the_guard_drops` :1469 -> tests a test helper; break "guard does not reset" fails four `a_failed_recovery_*` tests
- `readable_manifest_replays` :1321 (99 faults) -> `the_committed_manifest_and_the_published_index_carry_version_3` (durability_crash.rs), `recovery_publishes_the_prepared_times` (durability_crash.rs)

**tests/fixture.rs** (10 tests, 201 lines)

- `the_array_holds_entities_nothing_points_at_including_a_focus` :318 (101 faults) -> `the_committed_array_declares_into_a_store_that_reads_back_the_same_entities` (fixture.rs)
- `the_superseded_finding_is_retired_in_place_rather_than_removed` :342 (148 faults) -> `a_second_install_reports_the_body_it_replaced` (conventions.rs), `a_cycle_over_minted_ids_is_one_declaration` (mint.rs)
- `a_settled_finding_is_stored_with_its_own_type` :354 (148 faults) -> `a_reference_joins_the_list_in_every_stored_shape` (append.rs), `the_filter_recipe_renders_the_same_set_both_ways` (fixture.rs)
- `finding_receptacle_17_and_the_conventions_proposal_reference_each_other` :371 (149 faults) -> `one_field_prints_references_as_ids_and_other_values_as_json` (compact_read.rs), `every_readme_transcript_runs_and_prints_what_it_records` (readme_example.rs), `the_other_hot_paths_render_the_same_as_their_json_twins` (fixture.rs)
- `the_clusters_are_exactly_the_five_this_slice_walks` :387 (152 faults) -> `backlinks_on_part_of_at_depth_two_reaches_the_clusters_from_the_session` (fixture.rs), `missing_and_present_null_differ_exactly_where_the_table_says` (predicates.rs)
- `no_entity_in_the_store_is_retracted` :401 (137 faults) -> `drop_of_an_absent_field_of_a_stored_entity_changes_nothing` (cli_contract.rs), `a_where_on_rec_id_selects_by_identity_and_on_id_selects_data` (cli_contract.rs), `an_over_cap_graph_makes_the_naive_composition_answer_no_open_questions` (fixture.rs)
- `the_completeness_guard_reads_both_reasons_before_it_extracts_any_id` :795 -> tests a helper defined in the same test file, no product code
- `the_guide_prints_the_example_this_suite_executes` :600 (102 faults) -> `the_guide_prints_the_token_lines_this_suite_executes` (fixture.rs)
- `the_shipped_example_reaches_the_eight_open_questions_in_two_calls` :749 (194 faults) -> `filtering_the_reached_ids_for_open_status_names_the_eight_questions` (fixture.rs)
- `the_follow_variant_of_the_shipped_example_reaches_none_of_the_questions` :774 (154 faults) -> `the_one_call_recipe_names_the_eight_open_questions_in_both_spellings` (fixture.rs)

**tests/predicates.rs** (5 tests, 134 lines)

- `contains_matches_a_substring_or_an_array_member_and_nothing_else` :86 (22 faults) -> `every_readme_transcript_runs_and_prints_what_it_records` (readme_example.rs), `each_operator_holds_exactly_where_the_table_says` (predicate.rs)
- `empty_and_is_true_and_empty_or_is_false` :129 (12 faults) -> `the_six_must_pass_examples_select_what_the_design_says` (predicates.rs)
- `a_mixed_object_is_refused_naming_the_field` :236 (4 faults) -> `parse_refuses_a_mixed_object_naming_the_field` (predicate.rs)
- `an_in_or_exists_operand_of_the_wrong_shape_is_refused` :288 (4 faults) -> `an_operand_that_is_not_an_id_or_ids_is_refused` (refers.rs)
- `an_unknown_operator_and_a_clause_inside_a_field_condition_are_refused` :312 (5 faults) -> `a_malformed_clause_is_refused_naming_the_member` (some.rs), `a_misplaced_operator_is_refused_naming_its_position_and_never_a_field` (predicates.rs)

**tests/readme_example.rs** (2 tests, 136 lines)

- `the_worked_example_ends_with_a_0_2_traversal` :357 -> pins that the README prints a chosen example; `every_readme_transcript_runs_and_prints_what_it_records` runs whatever is printed
- `the_console_block_carries_the_whole_0_2_example` :406 -> same

**tests/render.rs** (1 tests, 20 lines)

- `the_notice_leads_the_document_above_a_body_ending_in_an_unclosed_fence` :87 (32 faults) -> `the_notice_leads_the_document_above_a_body_ending_in_an_unclosed_comment` (render.rs)

**tests/selection.rs** (2 tests, 78 lines)

- `depths_and_edges_are_result_scoped_while_frontier_and_dangling_are_walk_scoped` :218 (65 faults) -> `depths_are_result_scoped_and_the_frontier_is_not_cut_by_the_limit` (traversal.rs), `dangling_is_walk_scoped_and_not_cut_to_returned_sources` (traversal.rs)
- `truncation_reasons_stays_unique_and_names_only_the_result_limit` :264 (53 faults) -> `depths_are_result_scoped_and_the_frontier_is_not_cut_by_the_limit` (traversal.rs)

**tests/store_corruption.rs** (4 tests, 111 lines)

- `a_nested_identity_under_an_object_is_refused_naming_its_path` :325 (49 faults) -> `an_identity_path_escapes_object_keys_and_numbers_array_positions` (store_corruption.rs)
- `a_nested_identity_under_an_array_is_refused_naming_its_position` :346 (52 faults) -> `the_earliest_array_position_reports_the_identity` (store_corruption.rs)
- `a_nested_object_without_an_identity_loads` :588 (37 faults) -> `a_valid_nested_identity_loads` (store_corruption.rs), `an_ordinary_id_beside_a_structural_identity_is_not_validated_as_identity` (store_corruption.rs)
- `a_version_2_index_is_refused_by_version_and_writes_no_envelope` :138 (31 faults) -> `what_cannot_be_appended_is_refused_and_writes_nothing` (append.rs), `a_version_2_index_is_refused_by_version_before_anything_else` (durability_crash.rs)

**tests/traversal.rs** (6 tests, 223 lines)

- `edges_is_the_request_key_spelling_of_follow_empty` :343 (36 faults) -> `follow_empty_keeps_the_induced_edges_among_returned_objects` (traversal.rs), `edges_asks_for_a_traversal_that_follows_nothing` (spec.rs)
- `edges_beside_a_supplied_traversal_changes_nothing` :361 (10 faults) -> `a_traversal_query_adds_one_member_beside_the_pinned_0_1_envelope` (compatibility.rs), `edges_never_overrides_a_supplied_traversal` (spec.rs)
- `follow_empty_still_supplies_the_traversal_member` :391 (23 faults) -> `follow_empty_still_honours_backlinks_and_the_depth_bound` (traversal.rs), `follow_empty_keeps_the_induced_edges_among_returned_objects` (traversal.rs)
- `depth_one_puts_the_depth_one_discoveries_in_the_frontier` :547 (55 faults) -> `depths_are_result_scoped_and_the_frontier_is_not_cut_by_the_limit` (traversal.rs), `edges_follow_result_order_not_discovery_order` (traversal.rs)
- `a_wildcard_walk_over_the_five_clusters_moves_the_frontier_out_by_one` :602 (64 faults) -> `depths_are_result_scoped_and_the_frontier_is_not_cut_by_the_limit` (traversal.rs), `every_readme_transcript_runs_and_prints_what_it_records` (readme_example.rs), `depth_zero_is_valid_and_selects_the_roots_alone` (cli_contract.rs) and others
- `the_limit_cuts_depths_and_edges_but_not_the_frontier` :1096 (68 faults) -> `depths_are_result_scoped_and_the_frontier_is_not_cut_by_the_limit` (traversal.rs)

### REWRITE

None of these is in the deletion figures.

| Test | Assert instead |
|---|---|
| tests/durability_crash.rs:1439 `the_suite_covers_every_registered_boundary` | One test loops over `Boundary::COMMIT_PATH` and one over `RECOVERY_PATH`, starting the child once per boundary and passing its name in the environment. Coverage then holds by construction, and the 22 wrapper functions and the source-text search go. Each round asserts which files were published (ADJ-TESTS-10). |
| src/spec.rs:518 `the_ten_keys_are_accepted_and_nothing_else_is` | Put the accepted keys in one constant that the unknown-key refusal can also print, and assert on it. Otherwise drop "and nothing else" from the name and the six guesses from the body. |
| src/learn.rs single-sentence pins with no decision record behind them: :857, :1071, :1087, :1098, :1253, :1517, :1615, :1645, :1662, :1676, and the sentence lists in :1400 | One table of (section, sentence), holding only sentences whose loss would mislead a caller. Command and flag names come from test 9. |
| src/learn.rs:1246 `the_guide_says_stored_content_is_data_and_not_authority` | The whole sentence. Today it accepts the word "data" anywhere. |
| tests/dsl.rs:779 `the_same_two_defects_refuse_the_same_one_every_time` | Keep the order-of-refusal cases. Drop the repeat loop (:808-813) and the byte pin (:815-821). |
| tests/cli_contract.rs:427 `learn_prints_the_guide_on_stdout_and_touches_no_store` | Drop "0.2" from the words it requires (:434). |
| Checks that a message lacks "0.1" or "0.2" (sites in ADJ-TESTS-8) | Remove the assertion and keep the test. |
| tests/render.rs:386-391, tests/traversal.rs:1168-1176 | Remove these assertions. The exact comparison above each one already decides it. |
| tests/conventions.rs:617 `the_prose_carries_the_eight_items_...` | Keep the numbered-list check. Drop the word list. |

### KEEP: these look redundant and are not

The rows for store/mod.rs:1093 and :890, error.rs:1066 and main.rs:441 were shown by execution. The others are by reading.

| Test | What only it guards |
|---|---|
| src/store/mod.rs:1093 `a_store_that_is_not_there_is_refused_...` | `load` called directly on a missing store |
| src/error.rs:1066 `every_store_refusal_is_exit_one` | that every store refusal has a message, including the two no other test prints |
| src/store/mod.rs:1158 `a_top_level_manifest_is_not_an_explained_entry` | `manifest.json` is legal only inside a journal state |
| src/store/mod.rs:890 `the_walk_asks_the_shared_identity_predicate_...` | with the two whitespace-id tests, the only failures when identity starts trimming whitespace |
| src/store/mod.rs:1207 `an_index_less_store_holding_only_its_lock_...` | a crash before the first commit leaves a usable store |
| src/main.rs:441 `no_command_is_rejected_with_exit_two_...` | the only test that failed when "no command" was reported as another refusal |
| src/conventions.rs:2413 `a_layer_that_cannot_be_opened_is_an_error` | an unreadable layer that is not simply "not a directory" |
| tests/store_corruption.rs:455 and :477 (first key, first position) | which of several bad identities is reported; the inline copies go |
| tests/concurrency.rs:259 and tests/append.rs:194 | the only runs with real competing processes, even after test 3 |
| src/learn.rs:868, :877, :891, :916, :1118, :1134, :1159, :1187, :1604 | sentences that a decision record or backlog item obliges the guide to carry |
| src/learn.rs:1275, :1322, :1552 and the section-lookup tests (:953-1028) | printed examples are the executed ones; the key list; `learn <section>` |

## 4. Tests to add

All ten are written and pass in `tests-to-add.patch`. Each was seen to fail on the wrong changes it is meant for.

| # | Risk | Assertion | Level |
|---|---|---|---|
| 1 | Recovery drops its replay material before the replay is durable | the exact order of file-system calls for replaying a commit state: per file write, fsync, rename; then removals, directory fsync, rename to done, directory fsync; only then deletion | unit, journal.rs |
| 2 | A manifest removes a file outside the store | every reserved or unsafe name is refused in `puts` and in `removes` | unit, journal.rs (extend :963) |
| 3 | A write, or a recovery, outside the lock | the call log starts with one lock and ends with one unlock, with recovery and commit between them; a held lock also refuses a shared lock. This needs two test-only log entries in store/mod.rs | unit, store/mod.rs |
| 4 | Stored integers change value | -9223372036854775808 and 18446744073709551615 parse to themselves | unit, input.rs (extend :215) |
| 5 | Wrong numeric order | a property against exact `i128` arithmetic for m/2^s, plus fixed cases: fractions, a fraction against integer 0, a subnormal against 1 | unit, numeric.rs |
| 6 | Wrong sort order, or a panic | two keys with opposite directions; 2^53 against 2^53+1; two present nulls | unit, order.rs |
| 7 | A valid query refused, or a wrong notice | `keep` drops an entity whose sort value is an array; no refused pair of operators holds of any sampled value; a token with non-ASCII field and value; both truncation reasons in one notice | unit for select and predicate; integration for dsl and render |
| 8 | A user's own set misread or not found | a set of the user's own seeds `conventions-<name>`; it is found under `$HOME/.config`; the directory fixture is named `nested.md`; a key with a space; a CRLF fence | integration for the first two, unit for the rest |
| 9 | Guide content disappears | no section is empty; every command and every `q` flag that clap knows is in the guide. | unit, learn.rs and cli.rs |
| 10 | The documented jq program is broken | the block exists and jq exits 0; skip only when jq is not installed | tests/readme_example.rs |

One more belongs with the behaviour fix for TEST-Q-4 and is not in the patch: an id that holds a newline stays on one line of the notice, in Markdown and in tsv.

After test 5, `compare_is_total` and `compare_is_transitive` (numeric.rs:277, :288) can probably go too. I did not test that.

## 5. Systemic causes

These are inferences from the findings and from git history.

1. **Tests are added per phase and per level, and nothing removes them.** Many carry the ids of the phase that asked for them. A fact proved inline is proved again through the library and again through the binary. Suggested rule: a rule of the core is tested inline; the binary's tests cover wiring, exit codes and streams.
2. **Tests assert on text as a stand-in for behaviour.** Guide words, README examples, release numbers, comments and function names in the test source. These fail on harmless edits and pass when the thing they describe is missing.
3. **Fixtures vary structure but not values.** Most use one sort key, small positive integers, ASCII names and the set `hygiene`. That is why the surviving wrong changes gather in numbers, sort directions, non-ASCII text and a user's own sets.

## 6. Remediation order

1. **Store safety**: tests 1, 2, 3. Then delete the termination test in tests/concurrency.rs.
2. **Values**: tests 4, 5, 6. Then the deletions in numeric.rs and order.rs.
3. **Queries**: test 7, with the TEST-Q-4 fix and its test. Then the deletions in select, spec, walk, render_markdown, and tests/predicates, selection, traversal, render, dsl.
4. **Conventions**: test 8. Then the 21 inline and 5 integration deletions.
5. **Text**: tests 9 and 10. Then the learn.rs and readme_example.rs deletions, the learn.rs table and the release-number checks.
6. **Store duplicates**: with ADJ-STRUCTURE's ADJ-1 (delete `publish_file` and `Track`), the deletions in store/, entity, declare, error, store_corruption and durability_crash. Also delete the unreachable guard at src/walk.rs:283.
7. **The rest**: cli, main, cli_contract, compatibility and fixture deletions.
8. **Crash suite**: the loop rewrite, together with the change to where the applied boundaries arrive.

Groups 1 to 5 each put the replacement before the deletion that needs it. Groups 6 and 7 need no replacement.

## Examined and sound

- All test files, and the three reports' claims about surviving changes: none was wrong about survival.
- The commit path's order test, the refusal of damaged stores in tests/store_corruption.rs, and the newer files (append, replace, mint, census, compact_read, refers, some, keep, roundtrip): their tests fail for the reasons they state.
- The snapshot and the repository are unchanged.

## Not examined

- Behaviour on macOS. The new tests use no non-UTF-8 names and no unresolved temporary paths, which is what STD-003 asks, but I ran them only on Linux.
- Mutation testing of the reduced suite outside the store, declare, predicate and select. For the rest I rely on the recorded failures of the full run.
- Whether the 8 mutants that timed out in dsl.rs would be caught without the time limit.
- Mutation testing without `fault-injection`.
