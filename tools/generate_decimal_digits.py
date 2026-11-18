"""Gera blocos decimais Unicode da mesma versão Python usada pelo oráculo."""
from pathlib import Path
import unicodedata

zeroes: list[int] = [code for code in range(0x110000) if unicodedata.decimal(chr(code), None) == 0]
lines: list[str] = [
    '// Gerado por tools/generate_decimal_digits.py; não editar à mão.',
    f'// Unicode {unicodedata.unidata_version}; Python unicodedata.decimal, blocos Nd de 10 dígitos.',
    'pub(super) fn decimal_digit(value: char) -> Option<u8> {',
    f'    const ZEROES: [u32; {len(zeroes)}] = [',
]
for index in range(0, len(zeroes), 8):
    lines.append('        ' + ', '.join(f'0x{code:X}' for code in zeroes[index:index + 8]) + ',')
lines.extend([
    '    ];',
    '    let code = u32::from(value);',
    '    let index = ZEROES.partition_point(|zero| *zero <= code).checked_sub(1)?;',
    '    let digit = code - ZEROES[index];',
    '    (digit < 10).then_some(digit as u8)',
    '}',
    '',
])
Path('src/parser/decimal_digits.rs').write_text('\n'.join(lines))
