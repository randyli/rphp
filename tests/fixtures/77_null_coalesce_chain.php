<?php
// Test chained null coalescing

$a = null;
$b = null;
$c = "found";
$result = $a ?? $b ?? $c;
echo $result;   // found

$x = "first";
$y = "second";
$result2 = $x ?? $y;
echo $result2;  // first

// Null coalesce with non-null first value
$val = 42;
$result3 = $val ?? 0;
echo $result3;  // 42
