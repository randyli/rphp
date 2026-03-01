<?php
// Test break in while loop
$i = 0;
while ($i < 10) {
    if ($i == 5) {
        break;
    }
    echo $i;
    $i = $i + 1;
}
