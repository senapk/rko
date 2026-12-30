#!/usr/bin/env bash
set -euo pipefail

fail() {
    printf 'rko: %s\n' "$*" >&2
    exit 1
}

if [[ ${1:-} == --help || ${1:-} == -h ]]; then
    printf '%s\n' 'Uso: bash install.sh [TAG]' \
        'Sem TAG, instala a última versão estável publicada no GitHub.' \
        'Use RKO_INSTALL_DIR para alterar o destino (~/.local/bin por padrão).' \
        'Use RKO_REPOSITORY para baixar de outro repositório GitHub.'
    exit 0
fi

repository=${RKO_REPOSITORY:-senapk/rko}
tag=${1:-}
[[ $# -le 1 ]] || fail 'informe apenas a tag desejada'
[[ $repository =~ ^[A-Za-z0-9_-]+/[A-Za-z0-9_.-]+$ ]] ||
    fail 'RKO_REPOSITORY deve usar o formato DONO/REPOSITORIO'
[[ -z $tag || $tag =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]] ||
    fail 'informe uma tag no formato vMAJOR.MINOR.PATCH'

case "$(uname -s)/$(uname -m)" in
    Linux/x86_64) target=x86_64-unknown-linux-gnu ;;
    Linux/aarch64|Linux/arm64) target=aarch64-unknown-linux-gnu ;;
    Darwin/x86_64) target=x86_64-apple-darwin ;;
    Darwin/arm64) target=aarch64-apple-darwin ;;
    *) fail 'plataforma sem binário publicado' ;;
esac

destination=${RKO_INSTALL_DIR:-"$HOME/.local/bin"}
mkdir -p -- "$destination"
destination=$(cd -- "$destination" && pwd -P)
temporary=$(mktemp -d "$destination/.rko-install.XXXXXX")
trap 'rm -rf -- "$temporary"' EXIT

release_url="https://github.com/$repository/releases"
if [[ -n $tag ]]; then
    release_url="$release_url/download/$tag"
else
    release_url="$release_url/latest/download"
fi

asset="rko-$target"
curl --fail --silent --show-error --location --retry 2 \
    "$release_url/$asset.sha256" --output "$temporary/$asset.sha256"
curl --fail --silent --show-error --location --retry 2 \
    "$release_url/$asset" --output "$temporary/rko"

read -r expected < "$temporary/$asset.sha256"
[[ $expected =~ ^[a-fA-F0-9]{64}$ ]] || fail 'checksum inválido'
if command -v sha256sum >/dev/null 2>&1; then
    checksum=$(sha256sum < "$temporary/rko")
elif command -v shasum >/dev/null 2>&1; then
    checksum=$(shasum -a 256 < "$temporary/rko")
else
    fail 'sha256sum ou shasum é necessário'
fi
[[ ${checksum%% *} == "$expected" ]] || fail 'o checksum do binário não confere'

version=$(chmod 755 "$temporary/rko" && "$temporary/rko" --version)
[[ $version =~ ^rko\ [0-9]+\.[0-9]+\.[0-9]+$ ]] || fail 'versão do binário inválida'
[[ -z $tag || $version == "rko ${tag#v}" ]] || fail 'versão diferente da tag solicitada'
[[ ! -d "$destination/rko" ]] || fail "já existe um diretório em $destination/rko"
mv -f -- "$temporary/rko" "$destination/rko"
printf 'method = "managed"\nbinary = "rko"\n' > "$temporary/rko.install.toml"
mv -f -- "$temporary/rko.install.toml" "$destination/rko.install.toml"
printf '%s instalado em %s/rko\n' "$version" "$destination"
case ":${PATH:-}:" in
    *":$destination:"*) ;;
    *) printf 'Adicione %s ao PATH do seu shell.\n' "$destination" ;;
esac
