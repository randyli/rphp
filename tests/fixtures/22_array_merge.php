<?php
// Test: array_merge
$arr1 = [1, 2];
$arr2 = [3, 4];
$merged = array_merge($arr1, $arr2);
echo count($merged);
foreach ($merged as $v) {
    echo $v;
}
