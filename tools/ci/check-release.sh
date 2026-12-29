#!/bin/sh
# Проверяет, что в выпуске есть все файлы. Без SHA256SUMS.sig программа не
# примет обновление, а сделать подпись может только владелец ключа.
#
#   sh tools/ci/check-release.sh 0.1.2          опубликованный выпуск на GitHub
#   sh tools/ci/check-release.sh 0.1.2 папка    файлы перед публикацией
#
# Код завершения: 0 - все на месте, 1 - чего-то нет, 2 - проверить не удалось.
set -eu

fail() {
    echo "$1" >&2
    exit 2
}

version=${1:-}
folder=${2:-}
repository=${RO_REPOSITORY:-dubr1k/rustoffice}
echo "$version" | grep -Eq '^[0-9]+\.[0-9]+\.[0-9]+$' ||
    fail "Укажите версию, например: sh tools/ci/check-release.sh 0.1.2"

if [ -n "$folder" ]; then
    [ -d "$folder" ] || fail "Папки $folder нет"
    # Пустой файл равносилен отсутствующему.
    found=$(find "$folder" -maxdepth 1 -type f -size +0c -exec basename {} \;)
    place=$folder
else
    place="https://github.com/$repository/releases/tag/v$version"
    answer=$(curl -fsSL "https://api.github.com/repos/$repository/releases/tags/v$version") ||
        fail "Не удалось прочитать выпуск $place. Черновик без входа не виден: скачайте файлы и укажите папку"
    found=$(echo "$answer" | grep -Eo '"name": *"[^"]+"' | sed 's/^"name": *"//; s/"$//')
fi

missing=0
for name in \
    "RustOffice-$version-macos-arm64.zip" \
    "RustOffice-$version-macos-x86_64.zip" \
    "RustOffice-$version-windows-x64.zip" \
    "RustOffice-$version-windows-x64-Setup.exe" \
    "rustoffice-$version-linux-x86_64.tar.gz" \
    SHA256SUMS \
    SHA256SUMS.sig \
    THIRD-PARTY-NOTICES.txt; do
    if echo "$found" | grep -Fxq "$name"; then
        echo "есть  $name"
    else
        echo "НЕТ   $name"
        missing=$((missing + 1))
    fi
done

if [ "$missing" -gt 0 ]; then
    echo "Выпуск $version неполный, не хватает файлов: $missing. $place" >&2
    exit 1
fi
echo "Выпуск $version полный. $place"
