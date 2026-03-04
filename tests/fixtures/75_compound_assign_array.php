<?php
// Test compound assignment on array elements

$arr = [10, 20, 30];
$arr[0] += 5;
echo $arr[0];   // 15

$arr[1] -= 5;
echo $arr[1];   // 15

$arr[2] *= 2;
echo $arr[2];   // 60

$words = ["hello"];
$words[0] .= " world";
echo $words[0]; // hello world
