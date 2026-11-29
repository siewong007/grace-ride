# Shared libpq password helper that strips embedded passwords from PG URLs
# and writes them to a temporary 0600 pgpass file.
# Callers must initialize PGPASS_TMP="" and SAFE_PG_URL="" and remove "$PGPASS_TMP"
# in their EXIT trap.

prepare_pgpass_url() {
  local raw="$1"
  if [[ "$raw" =~ ^(postgres(ql)?://)([^:/@?#]+):([^@/?#]+)@(.+)$ ]]; then
    local scheme="${BASH_REMATCH[1]}"
    local user="${BASH_REMATCH[3]}"
    local pass="${BASH_REMATCH[4]}"
    local rest="${BASH_REMATCH[5]}"
    local esc_user="${user//\\/\\\\}"
    esc_user="${esc_user//:/\\:}"
    local esc_pass="${pass//\\/\\\\}"
    esc_pass="${esc_pass//:/\\:}"
    if [[ -z "${PGPASS_TMP:-}" ]]; then
      PGPASS_TMP="$(mktemp)"
      chmod 0600 "$PGPASS_TMP"
    fi
    printf '*:*:*:%s:%s\n' "$esc_user" "$esc_pass" > "$PGPASS_TMP"
    export PGPASSFILE="$PGPASS_TMP"
    SAFE_PG_URL="${scheme}${user}@${rest}"
  else
    SAFE_PG_URL="$raw"
  fi
}
