<?php
// Test: explode and implode
$str = "a,b,c";
$arr = explode(",", $str);
echo count($arr);
echo implode("-", $arr);
