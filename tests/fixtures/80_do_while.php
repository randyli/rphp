<?php
// Test do-while loop

$i = 1;
$sum = 0;
do {
    $sum += $i;
    $i++;
} while ($i <= 5);
echo $sum; // 15

// Do-while always executes at least once
$x = 100;
do {
    echo $x;
    $x++;
} while ($x < 100);
// prints 100

// Do-while with break
$j = 0;
do {
    if ($j == 3) {
        break;
    }
    $j++;
} while ($j < 10);
echo $j; // 3
