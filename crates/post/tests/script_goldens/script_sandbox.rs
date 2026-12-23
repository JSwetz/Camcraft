//! Provenance: issue #2069's user-source diagnostic contract, using original scripts.
//! Gate map: covers camcraft_post::post::js.

use camcraft_post::post::js::Script;

#[test]
fn syntax_errors_report_exact_user_line_and_column() {
    let error = match Script::load("// user line one\n\nvar x = ;\n") {
        Ok(_) => panic!("invalid user source must be refused"),
        Err(error) => error.to_string(),
    };
    assert!(error.contains("line 3, col 9"), "{error}");
}

#[test]
fn runtime_errors_report_exact_user_line_and_column() {
    let mut script = Script::load("// user line one\nfunction onOpen() {\n  throw new Error('user failure');\n}\n")
        .expect("valid user source");
    let error = script.call("onOpen", "").expect_err("user exception must be refused").to_string();
    assert!(error.contains("user failure"), "{error}");
    assert!(error.contains("user.cps:3:9"), "{error}");
}

fn load_error(source: &str) -> String {
    match Script::load(source) {
        Ok(_) => panic!("script must exceed its execution budget"),
        Err(error) => error.to_string(),
    }
}

#[test]
fn endless_top_level_loop_is_refused() {
    let error = load_error("while (true) {}");
    assert!(error.contains("loop iteration"), "{error}");
}

#[test]
fn endless_hook_loop_is_refused() {
    let mut script = Script::load("function onOpen() { while (true) {} }").unwrap();
    let error = script.call("onOpen", "").unwrap_err().to_string();
    assert!(error.contains("loop iteration"), "{error}");
}

#[test]
fn excessive_recursion_is_refused() {
    let error = load_error("function descend(n) { if (n) descend(n - 1); } descend(100);");
    assert!(error.contains("recursive calls"), "{error}");
}

#[test]
fn excessive_stack_is_refused() {
    let error = load_error("function f() {} f(...Array(5000).fill(0));");
    assert!(error.contains("stack"), "{error}");
}

#[test]
fn output_limit_covers_every_line_writer() {
    for write in ["writeln('x');", "writeBlock('x');", "writeBlankLine();", "write('x'); writeln();"] {
        let error = load_error(&format!("for (var i = 0; i < 100001; i++) {{ {write} }}"));
        assert!(error.contains("output") && error.contains("limit"), "{write}: {error}");
    }
}

#[test]
fn output_limit_counts_lines_across_hooks() {
    let mut script = Script::load(
        "function onOpen() { for (var i = 0; i < 60000; i++) writeln('x'); }\n\
         function onClose() { for (var i = 0; i < 60000; i++) writeln('y'); }",
    ).unwrap();
    script.call("onOpen", "").expect("first hook fits the budget");
    let error = script.call("onClose", "").unwrap_err().to_string();
    assert!(error.contains("output") && error.contains("limit"), "{error}");
}

#[test]
fn direct_output_buffer_writes_are_refused_at_run_boundary() {
    let cps = "function onOpen() { for (var i = 0; i < 100001; i++) OUT.push('x'); }";
    let error = camcraft_post::post::post(cps, &serde_json::json!({}), "")
        .unwrap_err().to_string();
    assert!(error.contains("output") && error.contains("limit"), "{error}");
}

#[test]
fn direct_output_buffer_writes_are_refused_before_drain() {
    let mut script = Script::load("for (var i = 0; i < 100001; i++) OUT.push('x');").unwrap();
    let error = script.drain().unwrap_err().to_string();
    assert!(error.contains("output") && error.contains("limit"), "{error}");
}

#[test]
fn caught_output_limit_error_is_still_refused() {
    let cps = "function onOpen() {\n  try {\n    for (var i = 0; i < 100001; i++) writeBlock('G01 X1');\n  } catch (e) {}\n}\n";
    let error = camcraft_post::post::post(cps, &serde_json::json!({}), "")
        .unwrap_err()
        .to_string();
    assert!(error.contains("output") && error.contains("limit"), "{error}");

    let mut script = Script::load(cps).unwrap();
    let call_err = script.call("onOpen", "").unwrap_err().to_string();
    assert!(call_err.contains("output") && call_err.contains("limit"), "{call_err}");
    let drain_err = script.drain().unwrap_err().to_string();
    assert!(drain_err.contains("output") && drain_err.contains("limit"), "{drain_err}");

    let top_level = "try { for (var i = 0; i < 100001; i++) writeBlock('G01 X1'); } catch (e) {}";
    let top_err = camcraft_post::post::post(top_level, &serde_json::json!({}), "")
        .unwrap_err()
        .to_string();
    assert!(top_err.contains("output") && top_err.contains("limit"), "{top_err}");

    let cleared = "function onOpen() {\n  try {\n    for (var i = 0; i < 100001; i++) writeBlock('G01 X1');\n  } catch (e) { _outputLimitExceeded = false; _outputLines = 0; OUT.length = 0; }\n}\n";
    let cleared_err = camcraft_post::post::post(cleared, &serde_json::json!({}), "")
        .unwrap_err()
        .to_string();
    assert!(cleared_err.contains("output") && cleared_err.contains("limit"), "{cleared_err}");
}

#[test]
fn top_level_repeat_bomb_is_refused() {
    let err = match Script::load("var bomb = 'x'.repeat(2 * 1024 * 1024);") {
        Ok(_) => panic!("repeat bomb must be refused"),
        Err(e) => e.to_string(),
    };
    assert!(err.contains("limit") || err.contains("repeat") || err.contains("RangeError"), "{err}");

    for bomb in [
        "Array(20000).fill(0).sort();",
        "Array(200000).fill('x').join('');",
        "eval('1 + 1');",
        "new Function('return 1')();",
        "'x'.padEnd(2 * 1024 * 1024, 'y');",
        "'x'.padStart(2 * 1024 * 1024);",
    ] {
        let err = match Script::load(bomb) {
            Ok(_) => panic!("expected refusal for {bomb}"),
            Err(e) => e.to_string(),
        };
        assert!(!err.is_empty(), "{bomb}");
    }
    Script::load("var a = 'x'.padStart(8, '0') + 'x'.padEnd(8) + 'x'.repeat(8) + [2, 1].sort().join();").expect("small calls stay valid");
}

/// #8341: the loop limit counts each call alone, so nested calls pass it. The
/// step budget stops the code while it runs, and gives the same count each time.
#[test]
fn nested_calls_at_top_level_are_stopped_at_the_step_budget() {
    use camcraft_post::post::js::limits::TOP_LEVEL_STEPS;
    let hang = "function f() { for (var i = 0; i < 900000; i++) {} }\nfor (var j = 0; j < 1000000; j++) f();";
    let run = |cps: &str| {
        let mut spent = 0;
        let got = Script::load_metered(cps, &mut spent).map(|_| ()).map_err(|e| e.to_string());
        (got, spent)
    };
    let (got, spent) = run(hang);
    let err = got.expect_err("a nested hang is refused");
    assert!(err.contains("evaluation limit"), "{err}");
    assert!((TOP_LEVEL_STEPS..TOP_LEVEL_STEPS + 1_000_000).contains(&spent), "stopped at the budget, not after the end: {spent}");
    let (caught, _) = run(&format!("try {{ {hang} }} catch (e) {{}}"));
    assert!(caught.expect_err("a script cannot catch the stop").contains("evaluation limit"));
    let (one, first) = run("for (var i = 0; i < 900000; i++) {}");
    one.expect("one long loop is under the budget, as before");
    assert_eq!(run("for (var i = 0; i < 900000; i++) {}").1, first, "the count does not depend on the computer");
}

#[test]
fn output_and_message_byte_limits_refuse_giant_lines_and_messages() {
    // 1) writeln byte limit (giant lines under line-count limit)
    let big_writeln = "function onOpen() { for (var i = 0; i < 64; i++) writeln('x'.repeat(131072)); }";
    let err = camcraft_post::post::post(big_writeln, &serde_json::json!({}), "")
        .unwrap_err()
        .to_string();
    assert!(err.contains("output") && err.contains("limit"), "{err}");

    // 2) write partial-line byte limit (never calls writeln)
    let big_write = "function onOpen() { for (var i = 0; i < 16; i++) write('x'.repeat(8192)); }";
    let err = camcraft_post::post::post(big_write, &serde_json::json!({}), "")
        .unwrap_err()
        .to_string();
    assert!(err.contains("output") && err.contains("limit") || err.contains("line"), "{err}");

    // 3) message() byte limit
    let big_msg = "function onOpen() { for (var i = 0; i < 64; i++) message('w'.repeat(4096)); }";
    let err = camcraft_post::post::post(big_msg, &serde_json::json!({}), "")
        .unwrap_err()
        .to_string();
    assert!(err.contains("message") && err.contains("limit"), "{err}");

    // 4) try-catch and direct buffer push bypasses still refuse at drain
    for bypass in [
        "function onOpen() { try { writeln('x'.repeat(70000)); } catch (e) {} }",
        "function onOpen() { try { message('w'.repeat(5000)); } catch (e) {} }",
        "function onOpen() { OUT.push('x'.repeat(70000)); }",
        "function onOpen() { MESSAGES.push('w'.repeat(5000)); }",
    ] {
        let err = camcraft_post::post::post(bypass, &serde_json::json!({}), "")
            .unwrap_err()
            .to_string();
        assert!(err.contains("limit"), "{bypass}: {err}");
    }
}
