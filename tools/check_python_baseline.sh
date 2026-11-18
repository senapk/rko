#!/usr/bin/env bash
# Executa a referência em grupos limitados por tempo e preserva status e logs.
set -u
project_dir=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
cd "$project_dir" || exit 2
python_bin="$project_dir/reference/tko-python/.venv/bin/python"
evidence_dir="$project_dir/docs/migration/evidence/baseline-repeat"
mkdir -p "$evidence_dir"
export PATH="$project_dir/reference/tko-python/.venv/bin:$PATH"
export npm_config_offline=true
printf 'group\texit_code\n' > "$evidence_dir/status.tsv"
aggregate_status=0
run_group() {
    local group_name=$1
    local seconds=$2
    shift 2
    timeout --signal=INT --kill-after=3s "${seconds}s" "$python_bin" -m pytest \
        -q -p no:cacheprovider --junitxml="$evidence_dir/$group_name.xml" "$@" \
        > "$evidence_dir/$group_name.txt" 2>&1
    local group_status=$?
    printf '%s\t%s\n' "$group_name" "$group_status" >> "$evidence_dir/status.tsv"
    printf '%s: exit %s\n' "$group_name" "$group_status"
    if ((group_status != 0)); then aggregate_status=1; fi
}
run_group nonui 90 --ignore=reference/tko-python/tests/ui_textual reference/tko-python/tests
for test_file in reference/tko-python/tests/ui_textual/test_*.py; do
    test_name=$(basename "$test_file" .py)
    run_group "$test_name" 30 "$test_file"
done
# 124 = limite do timeout; 137 = processo precisou de SIGKILL.
# Qualquer grupo não aprovado mantém o retorno global diferente de zero.
exit "$aggregate_status"
