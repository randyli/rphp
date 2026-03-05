<?php
class Calculator {
    public static function double($x) {
        return $x * 2;
    }

    public static function triple($x) {
        return $x * 3;
    }
}

$result = Calculator::double(7);
echo $result;
