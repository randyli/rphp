<?php
$double = fn($x) => $x * 2;
echo $double(5);

$factor = 3;
$multiply = fn($x) => $x * $factor;
echo $multiply(4);

// Nested arrow function
$add = fn($a, $b) => $a + $b;
echo $add(10, 20);
