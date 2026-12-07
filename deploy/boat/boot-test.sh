#!/bin/sh
set -eu

here="$(cd "$(dirname "$0")" && pwd)"
t="$(mktemp -d)"
trap 'rm -rf "$t"' EXIT
mkdir -p "$t/home/.nessa"
cat > "$t/home/.nessa/boot.env" <<'EOF'
export NESSA_BOOTSTRAP_TOKEN='it'\''s $HOME `x` secret'
export NESSA_SANDBOX='sbx-a'
EOF
cat > "$t/runner" <<'EOF'
#!/bin/sh
printf '%s|%s|%s|%s\n' "$*" "$NESSA_SANDBOX" "$NESSA_BOOTSTRAP_TOKEN" "$(umask)"
EOF
chmod +x "$t/runner"
boot() {
  umask 022
  env NESSA_BOOT_DELIVERED="$t/home/.nessa/boot.env" NESSA_BOOT_KEPT="$t/etc/boot.env" \
    NESSA_RUNNER="$t/runner" NESSA_BOOT_WAIT_SECONDS=3 sh "$here/nessa-sandbox-boot" run
}
fail() { echo "boot-test: $1" >&2; exit 1; }
# shellcheck disable=SC2016
want='run|sbx-a|it'"'"'s $HOME `x` secret|0022'

[ "$(boot)" = "$want" ] || fail "the first boot did not hand the runner the delivered environment and the caller's umask"
[ ! -e "$t/home/.nessa" ] || fail "the first boot left the delivered file where the sandbox user can read it"
[ "$(stat -c %a "$t/etc/boot.env")" = 600 ] || fail "the kept file is not private"
[ "$(boot)" = "$want" ] || fail "a resume did not start the runner from the kept file"
mkdir -p "$t/home/.nessa"
echo "export NESSA_SANDBOX='planted'" > "$t/home/.nessa/boot.env"
[ "$(boot)" = "$want" ] || fail "a file planted after the first boot reached the runner"
[ ! -e "$t/home/.nessa/boot.env" ] || fail "a file planted after the first boot was kept"
rm "$t/etc/boot.env"
if boot 2> "$t/said"; then fail "a boot with no boot file started the runner"; fi
grep -q "no boot file" "$t/said" || fail "a boot with no boot file did not say why"
echo "boot-test: 8 checks held"
