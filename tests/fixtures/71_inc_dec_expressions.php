<?php
// Test inc/dec in expressions and loops

// In for loop
$sum = 0;
for ($i = 0; $i < 5; $i++) {
    $sum += $i;
}
echo $sum;     // 10

// Pre-increment in expression
$x = 3;
$y = ++$x * 2;
echo $y;       // 8
echo $x;       // 4

// Post-increment in expression
$a = 3;
$b = $a++ * 2;
echo $b;       // 6
echo $a;       // 4
