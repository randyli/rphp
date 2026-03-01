<?php
// Test break in for loop
for ($i = 0; $i < 10; $i = $i + 1) {
    if ($i == 5) {
        break;
    }
    echo $i;
}
