<?php
// Test array append $arr[] = value

$arr = [];
$arr[] = "first";
$arr[] = "second";
$arr[] = "third";
echo count($arr);     // 3
echo $arr[0];          // first
echo $arr[1];          // second
echo $arr[2];          // third

// Append in loop
$nums = [];
for ($i = 1; $i <= 3; $i++) {
    $nums[] = $i * 10;
}
echo $nums[0];  // 10
echo $nums[1];  // 20
echo $nums[2];  // 30
