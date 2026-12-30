class RequestPathRules:
    @staticmethod
    def check(kind, text, expected):
        write = _behavior_written_path if kind == 'path' else _behavior_written_value
        written = write(text)
        answer = 'refused' if written is None else written.encode('utf-8').hex()
        assert answer == expected, (kind, text, written)
    @staticmethod
    def run():
        with open('table.txt', encoding='ascii') as table:
            lines = table.read().splitlines()
        for line in lines:
            kind, text, expected = line.split('\t')
            RequestPathRules.check(kind, bytes.fromhex(text).decode('utf-8'), expected)
        RequestPathRules.check('path', '/\ud800', 'refused')
        RequestPathRules.check('value', '\ud800', 'refused')
        policy = {'path': '/a/{name}', 'pathVariables': {'name': 0}}
        assert _behavior_exchange_path(policy, ['100% \u00e9']) == '/a/100%25%20%C3%A9'
        print(f'request path rules passed: {len(lines)}')

RequestPathRules.run()
