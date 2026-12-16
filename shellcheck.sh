#!/bin/sh

cd "$(dirname "$0")" || exit 1

find . -type f -name '*.sh' -not -path './target/*' -not -path './build/*' -not -path './.git/*' -print0 |
  xargs -0 shellcheck --severity=warning
