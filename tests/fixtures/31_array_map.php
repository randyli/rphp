<?php
function double($n) {
    return $n * 2;
}

$numbers = [1, 2, 3, 4, 5];
$doubled = array_map('double', $numbers);
echo $doubled[0];
echo " ";
echo $doubled[4];
