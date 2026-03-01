<?php
// Test continue in foreach loop
$arr = [1, 2, 3, 4, 5];
foreach ($arr as $val) {
    if ($val == 3) {
        continue;
    }
    echo $val;
}
