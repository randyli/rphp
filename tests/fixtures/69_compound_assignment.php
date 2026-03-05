<?php
// Test compound assignment operators: +=, -=, *=, /=, %=, .=

$x = 10;
$x += 5;
echo $x;       // 15

$x -= 3;
echo $x;       // 12

$x *= 2;
echo $x;       // 24

$x /= 4;
echo $x;       // 6

$x %= 4;
echo $x;       // 2

$s = "Hello";
$s .= " World";
echo $s;       // Hello World
