<?php
function is_even($n) {
    return $n % 2 == 0;
}

$numbers = [1, 2, 3, 4, 5, 6];
$evens = array_filter($numbers, 'is_even');
echo count($evens);
