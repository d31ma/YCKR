String decoded(String hexadecimal) => behavior_convert.utf8.decode([
      for (var index = 0; index < hexadecimal.length; index += 2)
        int.parse(hexadecimal.substring(index, index + 2), radix: 16),
    ]);

void check(String kind, String text, String? expected) {
  final answer = kind == 'path' ? BehaviorContext._writtenPath(text) : BehaviorContext._writtenValue(text);
  if (answer != expected) throw StateError('$kind $text: $answer');
}

void main() {
  final lines = behavior_io.File('table.txt').readAsLinesSync();
  for (final line in lines) {
    final fields = line.split('\t');
    final text = fields[1] == 'efbbbf6e616d65' ? '\ufeffname' : decoded(fields[1]);
    check(fields[0], text, fields[2] == 'refused' ? null : decoded(fields[2]));
  }
  check('path', '/\ud800', null);
  check('value', '\ud800', null);
  print('request path rules passed: ${lines.length}');
}
