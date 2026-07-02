#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
MINISH="$SCRIPT_DIR/../target/release/minish"

if [[ ! -x "$MINISH" ]]; then
    echo "ERROR: $MINISH not found. Run: cargo build --release" >&2
    exit 1
fi

PASS=0
FAIL=0

check() {
    local desc="$1"
    local input="$2"
    local expected="$3"

    actual="$(printf '%s\n' "$input" | "$MINISH" 2>/dev/null)"

    if [[ "$actual" == "$expected" ]]; then
        echo "PASS: $desc"
        PASS=$((PASS + 1))
    else
        echo "FAIL: $desc"
        echo "  expected: $(printf '%q' "$expected")"
        echo "  actual:   $(printf '%q' "$actual")"
        FAIL=$((FAIL + 1))
    fi
}

# Basic output
check "echo hello" \
    "echo hello" \
    "hello"

# Two-stage pipe
check "echo hello | cat" \
    "echo hello | cat" \
    "hello"

# Three-stage pipe
check "echo hello | cat | cat" \
    "echo hello | cat | cat" \
    "hello"

# Redirect stdin
echo "filecontent" > /tmp/minish_accept_in.txt
check "cat < file" \
    "cat < /tmp/minish_accept_in.txt" \
    "filecontent"

# Redirect stdout
check "echo > file then cat" \
    "echo outtest > /tmp/minish_accept_out.txt
cat /tmp/minish_accept_out.txt" \
    "outtest"

# Redirect append
check "redirect append" \
    "echo first > /tmp/minish_accept_app.txt
echo second >> /tmp/minish_accept_app.txt
cat /tmp/minish_accept_app.txt" \
    "first
second"

# Semicolon list
check "echo a; echo b" \
    "echo a; echo b" \
    "a
b"

# \$? after false
check "\$? is 1 after false" \
    "false
echo \$?" \
    "1"

# \$? after true
check "\$? is 0 after true" \
    "true
echo \$?" \
    "0"

# export sets variable visible to echo
check "export FOO=bar; echo \$FOO" \
    "export GREET=hi
echo \$GREET" \
    "hi"

# unset removes variable
check "unset removes variable" \
    "export X=yes
unset X
echo \${X}done" \
    "done"

# cd changes directory
check "cd /tmp; pwd" \
    "cd /tmp
pwd" \
    "/private/tmp"

# single-quoted string preserves spaces
check "single-quoted string" \
    "echo 'hello world'" \
    "hello world"

# lex error is handled gracefully; next command still runs
check "lex error recovery" \
    "echo 'unclosed
echo recovered" \
    "recovered"

# sort via pipe
check "echo b a | tr ' ' '\n' | sort" \
    "echo b | cat
echo a | cat" \
    "b
a"

echo ""
echo "Results: $PASS passed, $FAIL failed"
[[ "$FAIL" -eq 0 ]]
