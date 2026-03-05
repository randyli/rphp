<?php
// Test short list syntax [$a, $b] = $arr and skip positions

$arr = [1, 2, 3];
[$x, $y, $z] = $arr;
echo $x; // 1
echo $y; // 2
echo $z; // 3

// Skip first position
$data = [10, 20];
list(, $second) = $data;
echo $second; // 20
