<?php
$numbers = [1, 2, 3, 4, 5];

// array_map with anonymous function
$doubled = array_map(function($x) { return $x * 2; }, $numbers);
echo array_sum($doubled);

// array_filter with arrow function
$evens = array_filter($numbers, fn($x) => $x % 2 == 0);
echo count($evens);

// array_reduce with anonymous function
$sum = array_reduce($numbers, function($carry, $item) { return $carry + $item; }, 0);
echo $sum;
