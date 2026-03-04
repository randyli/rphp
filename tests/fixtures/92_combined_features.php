<?php
// Integration test combining Batch 3 features

// String interpolation + list destructuring
$data = ["Alice", 30];
list($name, $age) = $data;
echo "Name: $name";

// Short list + for multi-expr
$nums = [1, 2, 3];
[$a, $b, $c] = $nums;

$sum = 0;
for ($i = $a, $j = $c; $i <= $j; $i++, $j--) {
    $sum += $i + $j;
}
echo $sum;

// Nested interpolation
$greeting = "Hi {$name}!";
echo $greeting;
