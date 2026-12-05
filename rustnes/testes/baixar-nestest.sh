#!/bin/sh
# Baixa o nestest (ROM de teste da CPU, de kevtris, distribuição livre) e o
# log de referência que o teste da CPU compara linha a linha.
set -e
pasta="$(dirname "$0")/nestest"
mkdir -p "$pasta"
curl -fsSL -o "$pasta/nestest.nes" https://www.qmtpro.com/~nes/misc/nestest.nes
curl -fsSL -o "$pasta/nestest.log" https://www.qmtpro.com/~nes/misc/nestest.log
echo "pronto: $pasta"
