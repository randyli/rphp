<?php
// Test: Class inheritance
class Animal {
    public $name;

    public function __construct($n) {
        $this->name = $n;
    }

    public function speak() {
        echo "Animal speaks";
    }
}

class Dog extends Animal {
    public $breed;

    public function bark() {
        echo "Woof";
    }
}

$d = new Dog("Buddy");
echo $d->name;
echo " ";
$d->bark();
