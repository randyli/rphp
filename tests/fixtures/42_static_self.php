<?php
class Math {
    public static $value = 5;

    public static function getValue() {
        echo self::$value;
    }
}

Math::getValue();
