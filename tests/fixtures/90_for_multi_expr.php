<?php
// Test for loop with multiple expressions

$result = "";
for ($i = 0, $j = 10; $i < 3; $i++, $j--) {
    $result .= $j;
}
echo $result; // 1098
