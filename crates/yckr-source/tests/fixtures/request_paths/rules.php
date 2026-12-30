final class RequestPathRules {
    public static function check(string $kind,string $text,string $expected): void {
        $written=$kind==='path'?BehaviorBoundary::writtenPath($text):BehaviorBoundary::writtenValue($text);
        $answer=$written===null?'refused':bin2hex($written);
        if($answer!==$expected)throw new RuntimeException($kind.' '.$text.': '.$answer);
    }
    public static function run(): void {
        $lines=file('table.txt',FILE_IGNORE_NEW_LINES);
        foreach($lines as $line) {
            [$kind,$text,$expected]=explode("\t",$line);
            self::check($kind,hex2bin($text),$expected);
        }
        self::check('path',"/\xff",'refused');
        self::check('value',"\xff",'refused');
        $policy=['path'=>'/a/{name}','pathVariables'=>['name'=>0]];
        if(BehaviorBoundary::exchangePath($policy,["100% \u{e9}"])!=='/a/100%25%20%C3%A9')throw new RuntimeException('filled path');
        echo 'request path rules passed: '.count($lines)."\n";
    }
}
RequestPathRules::run();
