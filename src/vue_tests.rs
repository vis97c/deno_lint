// Copyright 2018-2024 the Deno authors. All rights reserved. MIT license.

use crate::linter::{LintConfig, LintFileOptions, Linter, LinterOptions};
use crate::rules::no_debugger::NoDebugger;
use crate::rules::no_undef::NoUndef;
use crate::rules::no_unused_vars::NoUnusedVars;
use deno_ast::{MediaType, ModuleSpecifier};
use std::borrow::Cow;

// Test suite verifying linting behavior for Vue Single File Components (`.vue`).
//
// This test ensures:
// 1. Script extraction preprocessor works correctly, mapping the parsed AST
//    accurately to original positions.
// 2. Vue-specific compiler macros like `defineProps` do not trigger `no-undef`.
// 3. Top-level variables and imports do not trigger `no-unused-vars` since they
//    are implicitly exported and accessible inside the Vue `<template>` block.
// 4. Nested unused variables inside inner scopes are still properly detected.
#[test]
fn vue_file_linting() {
  let linter = Linter::new(LinterOptions {
    rules: vec![
      Box::new(NoDebugger),
      Box::new(NoUndef),
      Box::new(NoUnusedVars),
    ],
    all_rule_codes: [
      Cow::from("no-debugger"),
      Cow::from("no-undef"),
      Cow::from("no-unused-vars"),
    ]
    .into_iter()
    .collect(),
    custom_ignore_file_directive: None,
    custom_ignore_diagnostic_directive: None,
  });

  let specifier = ModuleSpecifier::parse("file:///foo.vue").unwrap();
  let media_type = MediaType::from_specifier(&specifier);

  let source = r#"
<template>
  <div>Hello {{ msg }}</div>
</template>

<script setup lang="ts">
import { ref } from 'vue';
const msg = ref("world");
debugger;

// defineProps is a compiler macro, should be allowed in Vue files
const props = defineProps<{ foo: string }>();

function testFunc() {
  const unusedVal = 42;
}
</script>
"#;

  let (_, diagnostics) = linter
    .lint_file(LintFileOptions {
      specifier,
      source_code: source.to_string(),
      media_type,
      config: LintConfig {
        default_jsx_factory: None,
        default_jsx_fragment_factory: None,
      },
      external_linter: None,
    })
    .unwrap();

  // We expect exactly 2 diagnostics:
  // - `no-debugger` inside the script block
  // - `no-unused-vars` for `unusedVal` inside `testFunc`
  // We do NOT expect diagnostics for:
  // - Unused top-level imports (`ref`) or variables (`msg`, `props`), as they are exposed to the template
  // - Undefined variable for `defineProps`, which is a Vue compiler macro
  assert_eq!(diagnostics.len(), 2);

  // Verify debugger diagnostic is found at line 9, column 0 of the original file.
  let d_debugger = diagnostics
    .iter()
    .find(|d| d.details.code == "no-debugger")
    .unwrap();
  let range_debugger = d_debugger.range.as_ref().unwrap();
  let lc_debugger = range_debugger
    .text_info
    .line_and_column_index(range_debugger.range.start);
  assert_eq!(lc_debugger.line_index + 1, 9);
  assert_eq!(lc_debugger.column_index, 0);

  // Verify unused variable diagnostic is found at line 15, column 8 of the original file.
  let d_unused = diagnostics
    .iter()
    .find(|d| d.details.code == "no-unused-vars")
    .unwrap();
  let range_unused = d_unused.range.as_ref().unwrap();
  let lc_unused = range_unused
    .text_info
    .line_and_column_index(range_unused.range.start);
  assert_eq!(lc_unused.line_index + 1, 15);
  assert_eq!(lc_unused.column_index, 8);
}
