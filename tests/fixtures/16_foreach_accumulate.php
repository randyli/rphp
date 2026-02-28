<?php
// Test: Foreach with expressions in loop body
$numbers = [10, 20, 30];
$sum = 0;
foreach ($numbers as $n) {
    $sum = $sum + $n;
}
echo $sum;
