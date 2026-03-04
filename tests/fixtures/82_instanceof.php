<?php
// Test instanceof

class Animal {
    public $name;
    public function __construct($name) {
        $this->name = $name;
    }
}

class Dog extends Animal {
}

$dog = new Dog("Rex");

if ($dog instanceof Dog) {
    echo "isDog";
}

if ($dog instanceof Animal) {
    echo "isAnimal";
}

$animal = new Animal("Cat");
if ($animal instanceof Dog) {
    echo "WRONG";
} else {
    echo "notDog";
}
