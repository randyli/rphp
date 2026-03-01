<?php
// Test break in foreach loop
$arr = [1, 2, 3, 4, 5];
foreach ($arr as $val) {
    if ($val == 4) {
        break;
    }
    echo $val;
}
